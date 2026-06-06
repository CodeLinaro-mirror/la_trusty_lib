// Copyright 2026 Google LLC
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! In-memory mock for ISecureStorage AIDL interface

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use android_hardware_security_see_storage::aidl::android::hardware::security::see::storage::{
    CreationMode::CreationMode,
    Filesystem::Filesystem,
    IDir::BnDir,
    IDir::IDir,
    IFile::BnFile,
    IFile::IFile,
    ISecureStorage::BnSecureStorage,
    ISecureStorage::ISecureStorage,
    ISecureStorage::{ERR_ALREADY_EXISTS, ERR_NOT_FOUND},
    IStorageSession::BnStorageSession,
    IStorageSession::IStorageSession,
    OpenOptions::OpenOptions,
};
use android_hardware_security_see_storage::binder::{self, Interface, Strong};
use log::{debug, error, info};
use std::sync::Mutex;

fn err_not_found(msg: String) -> binder::Status {
    binder::Status::new_service_specific_error_str(ERR_NOT_FOUND, Some(&msg))
}

fn err_already_exists(msg: String) -> binder::Status {
    binder::Status::new_service_specific_error_str(ERR_ALREADY_EXISTS, Some(&msg))
}

/// Internal state of the mock filesystem
struct MockFs {
    files: BTreeMap<String, Vec<u8>>,
    open_files: BTreeMap<String, usize>,
}

impl MockFs {
    fn list_dir_entries(&self, path: &str) -> BTreeSet<String> {
        let prefix = if path.is_empty() { String::new() } else { format!("{}/", path) };
        let mut entries = BTreeSet::new();

        for key in self.files.range(prefix.clone()..) {
            if !prefix.is_empty() && !key.0.starts_with(&prefix) {
                break;
            }
            let suffix = &key.0[prefix.len()..];
            let entry = match suffix.find('/') {
                Some(idx) => &suffix[..idx + 1],
                None => suffix,
            };
            if !entry.is_empty() {
                entries.insert(entry.to_string());
            }
        }
        entries
    }

    fn decrement_open_count(&mut self, path: &str) {
        if let Some(count) = self.open_files.get_mut(path) {
            if *count > 1 {
                *count -= 1;
            } else {
                self.open_files.remove(path);
            }
        }
    }
}

/// A mock implementation of the Secure Storage service
pub struct SecureStorageMock {
    fs: Arc<Mutex<MockFs>>,
}

impl Default for SecureStorageMock {
    fn default() -> Self {
        Self::new()
    }
}

impl SecureStorageMock {
    /// Create a new, empty mock
    pub fn new() -> Self {
        info!("Creating new SecureStorageMock");
        Self {
            fs: Arc::new(Mutex::new(MockFs {
                files: BTreeMap::new(),
                open_files: BTreeMap::new(),
            })),
        }
    }

    /// Helper to pre-populate files for testing
    pub fn add_file(&self, path: &str, data: Vec<u8>) {
        debug!("Mock: adding file '{}' ({} bytes)", path, data.len());
        self.fs.lock().unwrap().files.insert(path.to_string(), data);
    }

    /// Helper to inspect file contents after a test
    pub fn get_file(&self, path: &str) -> Option<Vec<u8>> {
        self.fs.lock().unwrap().files.get(path).cloned()
    }

    /// Create a binder handle to this mock that can be passed to the wrapper
    pub fn to_binder(self) -> Strong<dyn ISecureStorage> {
        BnSecureStorage::new_binder(self, binder::BinderFeatures::default())
    }
}

impl Interface for SecureStorageMock {}

impl ISecureStorage for SecureStorageMock {
    fn startSession(
        &self,
        _filesystem: &Filesystem,
    ) -> binder::Result<Strong<dyn IStorageSession>> {
        info!("Mock: starting new session");
        Ok(BnStorageSession::new_binder(
            StorageSessionMock { fs: self.fs.clone() },
            binder::BinderFeatures::default(),
        ))
    }
}

struct StorageSessionMock {
    fs: Arc<Mutex<MockFs>>,
}

impl Interface for StorageSessionMock {}

impl IStorageSession for StorageSessionMock {
    fn openFile(&self, path: &str, options: &OpenOptions) -> binder::Result<Strong<dyn IFile>> {
        debug!("Mock: openFile '{}' with options {:?}", path, options);
        let mut fs = self.fs.lock().unwrap();
        let exists = fs.files.contains_key(path);

        match options.createMode {
            CreationMode::NO_CREATE if !exists => {
                error!("Mock: openFile failed - file '{}' not found", path);
                return Err(err_not_found(format!("file not found: {}", path)));
            }
            CreationMode::CREATE_EXCLUSIVE if exists => {
                error!("Mock: openFile failed - file '{}' already exists", path);
                return Err(err_already_exists(format!("file already exists: {}", path)));
            }
            CreationMode::CREATE | CreationMode::CREATE_EXCLUSIVE if !exists => {
                debug!("Mock: creating new file '{}'", path);
                fs.files.insert(path.to_string(), Vec::new());
            }
            _ => {}
        }

        if options.truncateOnOpen {
            debug!("Mock: truncating file '{}'", path);
            fs.files.insert(path.to_string(), Vec::new());
        }

        let count = fs.open_files.entry(path.to_string()).or_insert(0);
        *count += 1;

        Ok(BnFile::new_binder(
            FileMock { path: Arc::new(Mutex::new(path.to_string())), fs: self.fs.clone() },
            binder::BinderFeatures::default(),
        ))
    }

    fn deleteFile(&self, path: &str) -> binder::Result<()> {
        debug!("Mock: deleteFile '{}'", path);
        let mut fs = self.fs.lock().unwrap();
        fs.files.remove(path).ok_or_else(|| {
            error!("Mock: deleteFile failed - file '{}' not found", path);
            err_not_found(format!("file not found: {}", path))
        })?;
        Ok(())
    }

    fn commitChanges(&self) -> binder::Result<()> {
        debug!("Mock: commitChanges");
        Ok(())
    }

    fn openDir(&self, path: &str) -> binder::Result<Strong<dyn IDir>> {
        debug!("Mock: openDir '{}'", path);
        let fs = self.fs.lock().unwrap();
        let entries = fs.list_dir_entries(path);

        if entries.is_empty() && !path.is_empty() {
            error!("Mock: openDir failed - directory '{}' not found", path);
            return Err(err_not_found(format!("directory not found: {}", path)));
        }

        Ok(BnDir::new_binder(
            DirMock { entries: entries.into_iter().collect(), index: Mutex::new(0) },
            binder::BinderFeatures::default(),
        ))
    }

    fn stageChangesForCommitOnAbUpdateComplete(&self) -> binder::Result<()> {
        debug!("Mock: stageChangesForCommitOnAbUpdateComplete");
        Ok(())
    }

    fn abandonChanges(&self) -> binder::Result<()> {
        debug!("Mock: abandonChanges");
        Ok(())
    }

    fn renameFile(
        &self,
        current_path: &str,
        dest_path: &str,
        dest_create_mode: CreationMode,
    ) -> binder::Result<()> {
        debug!(
            "Mock: renameFile from '{}' to '{}' with mode {:?}",
            current_path, dest_path, dest_create_mode
        );
        let mut fs = self.fs.lock().unwrap();
        if !fs.files.contains_key(current_path) {
            error!("Mock: renameFile failed - source file '{}' not found", current_path);
            return Err(err_not_found(format!("source file not found: {}", current_path)));
        }

        if fs.open_files.get(current_path).cloned().unwrap_or(0) > 0 {
            error!("Mock: renameFile failed - source file '{}' is currently open", current_path);
            return Err(binder::Status::new_service_specific_error_str(
                -1,
                Some(&format!("file is open: {}", current_path)),
            ));
        }

        let dest_exists = fs.files.contains_key(dest_path);
        match dest_create_mode {
            CreationMode::NO_CREATE if !dest_exists => {
                error!("Mock: renameFile failed - destination file '{}' not found", dest_path);
                return Err(err_not_found(format!("destination file not found: {}", dest_path)));
            }
            CreationMode::CREATE_EXCLUSIVE if dest_exists => {
                error!("Mock: renameFile failed - destination file '{}' already exists", dest_path);
                return Err(err_already_exists(format!(
                    "destination file already exists: {}",
                    dest_path
                )));
            }
            _ => {}
        }

        let data = fs.files.remove(current_path).unwrap();
        fs.files.insert(dest_path.to_string(), data);
        Ok(())
    }
}

struct FileMock {
    path: Arc<Mutex<String>>,
    fs: Arc<Mutex<MockFs>>,
}

impl Interface for FileMock {}

impl IFile for FileMock {
    fn getSize(&self) -> binder::Result<i64> {
        let fs = self.fs.lock().unwrap();
        let path = self.path.lock().unwrap();
        let size = fs.files.get(&*path).map(|d| d.len() as i64).unwrap_or(0);
        debug!("Mock: getSize for '{}' = {}", *path, size);
        Ok(size)
    }

    fn setSize(&self, size: i64) -> binder::Result<()> {
        let mut fs = self.fs.lock().unwrap();
        let path = self.path.lock().unwrap();
        debug!("Mock: setSize for '{}' to {}", *path, size);
        let data = fs.files.get_mut(&*path).ok_or_else(|| {
            error!("Mock: setSize failed - file '{}' not found", *path);
            err_not_found(format!("file not found: {}", *path))
        })?;
        data.resize(size as usize, 0);
        Ok(())
    }

    fn read(&self, count: i64, offset: i64) -> binder::Result<Vec<u8>> {
        let fs = self.fs.lock().unwrap();
        let path = self.path.lock().unwrap();
        debug!("Mock: read from '{}' (count={}, offset={})", *path, count, offset);

        let data = fs.files.get(&*path).ok_or_else(|| {
            error!("Mock: read failed - file '{}' not found", *path);
            err_not_found(format!("file not found: {}", *path))
        })?;

        let start = offset as usize;
        let end = core::cmp::min(start + count as usize, data.len());
        if start > data.len() {
            Ok(Vec::new())
        } else {
            Ok(data[start..end].to_vec())
        }
    }

    fn write(&self, offset: i64, buffer: &[u8]) -> binder::Result<i64> {
        let mut fs = self.fs.lock().unwrap();
        let path = self.path.lock().unwrap();
        debug!("Mock: write to '{}' (len={}, offset={})", *path, buffer.len(), offset);

        let data = fs.files.get_mut(&*path).ok_or_else(|| {
            error!("Mock: write failed - file '{}' not found", *path);
            err_not_found(format!("file not found: {}", *path))
        })?;

        let offset = offset as usize;
        let end = offset + buffer.len();
        if end > data.len() {
            data.resize(end, 0);
        }
        data[offset..end].copy_from_slice(buffer);
        Ok(buffer.len() as i64)
    }

    fn rename(&self, dest_path: &str, dest_create_mode: CreationMode) -> binder::Result<()> {
        let mut fs = self.fs.lock().unwrap();
        let mut path = self.path.lock().unwrap();
        debug!("Mock: IFile::rename from '{}' to '{}'", *path, dest_path);

        if !fs.files.contains_key(&*path) {
            error!("Mock: IFile::rename failed - source file '{}' not found", *path);
            return Err(err_not_found(format!("source file not found: {}", *path)));
        }

        let dest_exists = fs.files.contains_key(dest_path);
        match dest_create_mode {
            CreationMode::NO_CREATE if !dest_exists => {
                error!("Mock: IFile::rename failed - destination file '{}' not found", dest_path);
                return Err(err_not_found(format!("destination file not found: {}", dest_path)));
            }
            CreationMode::CREATE_EXCLUSIVE if dest_exists => {
                error!(
                    "Mock: IFile::rename failed - destination file '{}' already exists",
                    dest_path
                );
                return Err(err_already_exists(format!(
                    "destination file already exists: {}",
                    dest_path
                )));
            }
            _ => {}
        }

        let data = fs.files.remove(&*path).unwrap();
        fs.files.insert(dest_path.to_string(), data);

        // Update open_files tracking
        fs.decrement_open_count(&*path);
        *fs.open_files.entry(dest_path.to_string()).or_insert(0) += 1;

        *path = dest_path.to_string();
        Ok(())
    }
}

impl Drop for FileMock {
    fn drop(&mut self) {
        let mut fs = self.fs.lock().unwrap();
        let path = self.path.lock().unwrap();
        debug!("Mock: dropping FileMock for '{}'", *path);
        fs.decrement_open_count(&*path);
    }
}

struct DirMock {
    entries: Vec<String>,
    index: Mutex<usize>,
}

impl Interface for DirMock {}

impl IDir for DirMock {
    fn readNextFilenames(&self, max_count: i32) -> binder::Result<Vec<String>> {
        let mut index = self.index.lock().unwrap();
        let start = *index;
        let end = if max_count <= 0 {
            self.entries.len()
        } else {
            core::cmp::min(start + max_count as usize, self.entries.len())
        };
        debug!("Mock: readNextFilenames (max={}, range={}..{})", max_count, start, end);
        let result = self.entries[start..end].to_vec();
        *index = end;
        Ok(result)
    }
}
