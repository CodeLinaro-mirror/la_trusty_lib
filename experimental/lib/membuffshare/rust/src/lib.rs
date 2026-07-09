/*
 * Copyright (C) 2025 The Android Open Source Project
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *      http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

//! Implementation of the `IMemoryBufferShareVm` AIDL interface.

use android_trusty_membuf::aidl::android::trusty::membuf::{
    IMemoryBufferContext::BnMemoryBufferContext, IMemoryBufferContext::IMemoryBufferContext,
    IMemoryBufferShareVm::BnMemoryBufferShareVm, IMemoryBufferShareVm::IMemoryBufferShareVm,
    MemoryBufferToken::MemoryBufferToken, ShareMemoryBufferResult::ShareMemoryBufferResult,
};
use binder::{self, ParcelFileDescriptor, Strong};
use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};
use std::sync::{LazyLock, Mutex};
use thiserror::Error;
use tipc::Handle;

pub use dma_mem_importer::BufferType;

#[derive(Error, Debug)]
pub enum MemBufferVmServiceError {
    #[error("failed allocate memory")]
    AllocationError,
    #[error("element not found")]
    NotFound,
    #[error("error found when using handle")]
    HandleError,
    #[error("system found in a bad state")]
    BadState,
    #[error("invalid parameter provided")]
    BadParameter,
}

// We currently use a 64 bit random number for our tokens. These tokens are used as keys to retrieve
// the corresponding memory handle.
#[derive(Clone, Copy, Eq)]
pub struct SecureTokenKey(pub [u8; 64]);

impl PartialEq for SecureTokenKey {
    fn eq(&self, other: &Self) -> bool {
        if self.0.len() != other.0.len() {
            return false;
        }
        openssl::memcmp::eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for SecureTokenKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SecureTokenKey(")?;
        for byte in &self.0[..8] {
            write!(f, "{:02x}", byte)?;
        }
        write!(f, "...[truncated])")
    }
}

impl TryFrom<&[u8]> for SecureTokenKey {
    type Error = std::array::TryFromSliceError;

    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let arr: [u8; 64] = value.try_into()?;
        Ok(SecureTokenKey(arr))
    }
}

type TokenKey = SecureTokenKey;

#[derive(Debug)]
struct Token {
    key: TokenKey,
    handle: Handle,
    ipa: u64,
    len_bytes: u64,
}

// We are using a vector to store our tokens/handle pairs and then perform a search when presented
// with a token. Because this service is local to a process I don't expect the list to be large
struct TokenList(Vec<Token>);

impl TokenList {
    /// Creates a `TokenList`
    fn new() -> Self {
        Self(Vec::new())
    }

    /// Adds a new token/handle pair to the list
    fn append(
        &mut self,
        key: TokenKey,
        handle: Handle,
        ipa: u64,
        len_bytes: u64,
    ) -> Result<(), MemBufferVmServiceError> {
        self.0.try_reserve(1).map_err(|_| {
            log::error!("couldn't reserve space for token");
            MemBufferVmServiceError::AllocationError
        })?;
        let token = Token { key, handle, ipa, len_bytes };
        self.0.push(token);
        Ok(())
    }

    fn get_object_ipa_size(&self, key: TokenKey) -> Result<(u64, u64), MemBufferVmServiceError> {
        let token = self.0.iter().find(|element| element.key == key).ok_or_else(|| {
            log::error!("didn't find token: {:?}", key);
            MemBufferVmServiceError::NotFound
        })?;
        Ok((token.ipa, token.len_bytes))
    }

    /// Given a key, it searchs for the corresponding handle and returns a duplicate of it. This
    /// handle will need to be closed before the token can be used to release the memory area
    /// on the kernel service.
    fn clone_handle(&self, key: TokenKey) -> Result<Handle, MemBufferVmServiceError> {
        let token = self.0.iter().find(|element| element.key == key).ok_or_else(|| {
            log::error!("didn't find token: {:?}", key);
            MemBufferVmServiceError::NotFound
        })?;
        token.handle.try_clone().map_err(|e| {
            log::error!("couldn't clone token: {:?}", e);
            MemBufferVmServiceError::HandleError
        })
    }

    /// Given a key, it removes the entry from the vector and returns it.
    fn extract_handle(&mut self, key: TokenKey) -> Result<Handle, MemBufferVmServiceError> {
        let token_pos = self.0.iter().position(|element| element.key == key).ok_or_else(|| {
            log::error!("didn't find token: {:?}", key);
            MemBufferVmServiceError::NotFound
        })?;
        let token = self.0.swap_remove(token_pos);
        Ok(token.handle)
    }
}

// Global list of all token/handle pairs
static DEVICE_KEY_OBJECT: LazyLock<Mutex<TokenList>> =
    LazyLock::new(|| Mutex::new(TokenList::new()));

/// Implementation of a `IMemoryBufferContext` interface
pub struct MemoryBufferContext {
    memory_token: Mutex<Option<TokenKey>>,
    ipa: u64,
}

impl binder::Interface for MemoryBufferContext {}

impl IMemoryBufferContext for MemoryBufferContext {
    fn getPortableToken(&self) -> binder::Result<MemoryBufferToken> {
        let guard = self.memory_token.lock().map_err(|_| {
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Mutex is poisoned"),
            )
        })?;
        let token_bytes = guard.as_ref().ok_or_else(|| {
            log::error!("Memory handle has been released");
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Memory handle has been released"),
            )
        })?;
        let mut token_vector = Vec::new();
        token_vector.try_reserve(token_bytes.0.len()).map_err(|_| {
            log::error!("couldn't allocate token vector");
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"couldn't allocate token vector"),
            )
        })?;
        token_vector.extend_from_slice(&token_bytes.0);
        Ok(MemoryBufferToken { token: token_vector })
    }

    fn releaseMemoryBufferContext(&self) -> binder::Result<i32> {
        let mut guard = self.memory_token.lock().map_err(|_| {
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Mutex is poisoned"),
            )
        })?;
        let memory_token = guard.take().ok_or_else(|| {
            log::error!("Memory handle has been released");
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Memory handle has been released"),
            )
        })?;
        let handle = DEVICE_KEY_OBJECT
            .lock()
            .map_err(|_| {
                binder::Status::new_exception(
                    binder::ExceptionCode::ILLEGAL_STATE,
                    Some(c"device key object Mutex is poisoned"),
                )
            })?
            .extract_handle(memory_token)
            .map_err(|e| {
                log::error!("Failed to get handle from token: {:?}", e);
                binder::Status::new_exception(
                    binder::ExceptionCode::ILLEGAL_STATE,
                    Some(c"Failed to retrieve handle from given token"),
                )
            })?;
        dma_mem_importer::release_dma_object(handle, self.ipa).map_err(|e| {
            log::error!("Failed to release DMA object: {:?}", e);
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Failed to release DMA object"),
            )
        })?;
        Ok(0)
    }
}

impl MemoryBufferContext {
    /// Given a token, returns a `ParcelFileDescriptor` that can be used to map that area. Any
    /// mappings and the `ParcelFileDescriptor` will need to be unmapped and closed before
    /// releasing the kernel objects representing these areas.
    pub fn get_parcel_file_descriptor(
        token: &[u8],
    ) -> Result<ParcelFileDescriptor, MemBufferVmServiceError> {
        let token: TokenKey = token.try_into().map_err(|_| {
            log::error!("provided token key is not valid");
            MemBufferVmServiceError::BadParameter
        })?;
        let handle = DEVICE_KEY_OBJECT
            .lock()
            .map_err(|_| {
                log::error!("device key object Mutex is poisoned");
                MemBufferVmServiceError::BadState
            })?
            .clone_handle(token)
            .map_err(|e| {
                log::error!("Couldn't clone handle from token: {:?}", e);
                MemBufferVmServiceError::BadState
            })?;
        let fd = handle.into_raw_fd();
        // SAFETY: fd is a valid file descriptor at this point that can be
        // transferred to the ParcelFileDescriptor.
        let ofd = unsafe { OwnedFd::from_raw_fd(fd) };
        let pfd = ParcelFileDescriptor::new(ofd);
        Ok(pfd)
    }

    pub fn get_memory_object_type(token: &[u8]) -> Result<BufferType, MemBufferVmServiceError> {
        let token: TokenKey = token.try_into().map_err(|_| {
            log::error!("provided token key is not valid");
            MemBufferVmServiceError::BadParameter
        })?;
        let (ipa, len) = DEVICE_KEY_OBJECT
            .lock()
            .map_err(|_| {
                log::error!("device key object Mutex is poisoned");
                MemBufferVmServiceError::BadState
            })?
            .get_object_ipa_size(token)?;
        dma_mem_importer::get_memory_range_object_type(ipa, len).map_err(|e| {
            log::error!("Couldn't get memory object type: {:?}", e);
            MemBufferVmServiceError::BadParameter
        })
    }

    fn new_binder(memory_token: TokenKey, ipa: u64) -> Strong<dyn IMemoryBufferContext> {
        let context = MemoryBufferContext { memory_token: Mutex::new(Some(memory_token)), ipa };
        BnMemoryBufferContext::new_binder(context, binder::BinderFeatures::default())
    }
}

// In case the `MemoryBufferContext` has not been released after dropping the main object, we will
// try to do it at the drop point.
impl Drop for MemoryBufferContext {
    fn drop(&mut self) {
        let Ok(mut guard) = self.memory_token.lock() else {
            return;
        };
        let Some(memory_token) = guard.take() else {
            return;
        };
        log::error!("MemoryBufferContext deleted before releasing handle: {:?}", memory_token);
        let Ok(mut guard) = DEVICE_KEY_OBJECT.lock() else {
            log::error!("Mutex was poisoned when trying to drop mem context");
            return;
        };
        match guard.extract_handle(memory_token) {
            Ok(handle) => {
                if let Err(e) = dma_mem_importer::release_dma_object(handle, self.ipa) {
                    log::error!("Failed to release DMA object: {:?}", e);
                }
            }
            Err(_) => {
                log::error!("Couldn't find token when trying to drop mem context");
            }
        }
    }
}

/// Implementation of the `IMemoryBufferShareVm` interface
pub struct MemoryBufferShareVm;

impl binder::Interface for MemoryBufferShareVm {}

impl MemoryBufferShareVm {
    /// Creates a new `IMemoryBufferShareVm` binder object
    pub fn new_binder() -> Strong<dyn IMemoryBufferShareVm> {
        let context = MemoryBufferShareVm;
        BnMemoryBufferShareVm::new_binder(context, binder::BinderFeatures::default())
    }
}

impl IMemoryBufferShareVm for MemoryBufferShareVm {
    fn shareMemoryBuffer(
        &self,
        ipa: i64,
        size_bytes: i32,
    ) -> binder::Result<ShareMemoryBufferResult> {
        if size_bytes < 0 {
            log::error!("size_bytes is negative");
            return Err(binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_ARGUMENT,
                Some(c"size_bytes is negative"),
            ));
        }
        if ipa < 0 {
            log::error!("ipa is negative");
            return Err(binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_ARGUMENT,
                Some(c"ipa is negative"),
            ));
        }
        let ipa = ipa as u64;
        let size_bytes = size_bytes as u64;
        let dma_buff = dma_mem_importer::create_dma_object(ipa, size_bytes).map_err(|e| {
            log::error!("Failed to create DMA object: {:?}", e);
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Failed to create DMA object"),
            )
        })?;
        let mut token_bytes = [0; 64];
        openssl::rand::rand_bytes(&mut token_bytes[..]).map_err(|e| {
            log::error!("couldn't get random bytes for token: {:?}", e);
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"couldn't get random bytes for token"),
            )
        })?;
        let token = SecureTokenKey(token_bytes);
        let mut guard = DEVICE_KEY_OBJECT.lock().map_err(|_| {
            log::error!("Mutex is poisoned");
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"Mutex is poisoned"),
            )
        })?;
        guard.append(token, dma_buff, ipa, size_bytes).map_err(|_| {
            log::error!("couldn't add new token");
            binder::Status::new_exception(
                binder::ExceptionCode::ILLEGAL_STATE,
                Some(c"couldn't add new token"),
            )
        })?;
        let context = MemoryBufferContext::new_binder(token, ipa);
        let result = ShareMemoryBufferResult { context: Some(context) };
        Ok(result)
    }
}
