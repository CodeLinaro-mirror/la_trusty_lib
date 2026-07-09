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
use core::ffi::CStr;
use tipc::{Handle, MAX_MSG_HANDLES, TipcError};
use zerocopy::{FromBytes, IntoBytes};

#[allow(dead_code)]
mod sys {
    include!(env!("BINDGEN_INC_FILE"));
}

#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq)]
pub enum BufferType {
    HostAccessibleBuffer,
    SecureDisplayFrameBuffer,
    SecureVideoDecoderInput,
}

impl TryFrom<i64> for BufferType {
    type Error = TipcError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            x if x == sys::HOST_ACCESSIBLE_BUFFER as i64 => Ok(BufferType::HostAccessibleBuffer),
            x if x == sys::SECURE_DISPLAY_FRAME_BUFFER as i64 => {
                Ok(BufferType::SecureDisplayFrameBuffer)
            }
            x if x == sys::SECURE_VIDEO_DECODER_INPUT as i64 => {
                Ok(BufferType::SecureVideoDecoderInput)
            }
            _ => Err(TipcError::InvalidData),
        }
    }
}

impl BufferType {
    pub fn is_protected(&self) -> bool {
        match self {
            Self::SecureDisplayFrameBuffer | Self::SecureVideoDecoderInput => true,
            Self::HostAccessibleBuffer => false,
        }
    }
}

fn connect_to_dma_importer_service() -> Result<Handle, TipcError> {
    let port =
        CStr::from_bytes_with_nul(sys::DMAIMPORTER_PORT).map_err(|_| TipcError::InvalidData)?;
    tipc::Handle::connect(port)
}

fn handle_dma_importer_response(
    handle: &Handle,
    expected_handle_count: usize,
    recv_handles: &mut [Option<Handle>],
    error_context: &str,
) -> Result<i64, TipcError> {
    let mut buf = [0u8; std::mem::size_of::<sys::dmaimporter_res>()];
    let (byte_count, handle_count) =
        handle.recv_vectored(&mut [buf.as_mut_slice()], recv_handles).inspect_err(|e| {
            log::error!("Error found receiving response : {:?}", e);
        })?;

    if byte_count != std::mem::size_of::<sys::dmaimporter_res>()
        || handle_count != expected_handle_count
    {
        log::error!(
            "Error {}: byte_count: {}, handle_count: {}",
            error_context,
            byte_count,
            handle_count
        );
        return Err(TipcError::InvalidData);
    }

    let res = sys::dmaimporter_res::ref_from_bytes(buf.as_ref()).map_err(|e| {
        log::error!("Error {}: failed to parse response {:?}", error_context, e);
        TipcError::InvalidData
    })?;

    if res.cmd_response < 0 {
        log::error!("Error {}: res.cmd_response: {}", error_context, res.cmd_response);
        return Err(TipcError::InvalidData);
    }
    Ok(res.cmd_response)
}

/// Creates a reference to a DMA memory range shared by the host by calling into the Trusty DMA
/// kernel service.
///
/// # Arguments
/// * `ipa` - intermediate physical address of the start of the range
/// * `len` - length in bytes of the range. Has to be a multiple of a page/granule
///
/// # Returns
/// A Handle to the mapped memory object. If the Caller dups the handle, all extra copies will need
/// to be closed (an any mapped memory released) before calling `release_dma_object`
pub fn create_dma_object(ipa: u64, len: u64) -> Result<Handle, TipcError> {
    let handle = connect_to_dma_importer_service()?;
    let req = sys::dmaimporter_req { cmd: sys::MAP_IPA, len, ipa, reserved: 0 };
    handle.send(&req.as_bytes())?;

    let mut handles: [Option<Handle>; MAX_MSG_HANDLES] = Default::default();
    handle_dma_importer_response(&handle, 1, &mut handles, "receiving dma object")?;

    handles[0].take().ok_or_else(|| {
        log::error!("Error receiving dma object: no handle");
        TipcError::InvalidData
    })
}

/// Frees a memory range previously mapped by calling `create_dma_object`.
///
/// # Arguments
/// * `handle` - handle of the memory object to release. There shall not be any remaining mapped
///   areas or copies of this handlex previous to this call because in that case the kernel service
///   won't be able to free the area
/// * `ipa` - intermediate physical address of the start of the mapped range
pub fn release_dma_object(handle: Handle, ipa: u64) -> Result<(), TipcError> {
    let service_handle = connect_to_dma_importer_service()?;
    // len is not used in the release command
    std::mem::drop(handle);
    let req = sys::dmaimporter_req { cmd: sys::RELEASE_IPA, len: 0, ipa, reserved: 0 };
    service_handle.send(&req.as_bytes())?;

    let mut handles: [Option<Handle>; MAX_MSG_HANDLES] = Default::default();
    handle_dma_importer_response(&service_handle, 0, &mut handles, "releasing dma object")?;
    Ok(())
}

pub fn get_memory_range_object_type(ipa: u64, len: u64) -> Result<BufferType, TipcError> {
    let handle = connect_to_dma_importer_service()?;
    let req = sys::dmaimporter_req { cmd: sys::MEMORY_RANGE_TYPE, len, ipa, reserved: 0 };
    handle.send(&req.as_bytes())?;

    let mut handles: [Option<Handle>; MAX_MSG_HANDLES] = Default::default();
    let cmd_response =
        handle_dma_importer_response(&handle, 0, &mut handles, "memory range object type")?;

    let buffer_type: BufferType = cmd_response.try_into().inspect_err(|_| {
        log::error!("Received unknown buffer object type: {}", cmd_response);
    })?;
    Ok(buffer_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tipc::TipcError;

    test::init!();

    #[test]
    fn test_buffer_type_try_from_i64() {
        assert_eq!(
            BufferType::try_from(sys::HOST_ACCESSIBLE_BUFFER as i64),
            Ok(BufferType::HostAccessibleBuffer)
        );
        assert_eq!(
            BufferType::try_from(sys::SECURE_DISPLAY_FRAME_BUFFER as i64),
            Ok(BufferType::SecureDisplayFrameBuffer)
        );
        assert_eq!(
            BufferType::try_from(sys::SECURE_VIDEO_DECODER_INPUT as i64),
            Ok(BufferType::SecureVideoDecoderInput)
        );

        // Invalid conversions
        assert_eq!(BufferType::try_from(-1i64), Err(TipcError::InvalidData));
        assert_eq!(BufferType::try_from(999i64), Err(TipcError::InvalidData));
    }

    #[test]
    fn test_buffer_type_is_protected() {
        assert!(!BufferType::HostAccessibleBuffer.is_protected());
        assert!(BufferType::SecureDisplayFrameBuffer.is_protected());
        assert!(BufferType::SecureVideoDecoderInput.is_protected());
    }
}
