# Copyright (C) 2026 The Android Open Source Project
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#      http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#

LOCAL_DIR := $(GET_LOCAL_DIR)

MODULE := $(LOCAL_DIR)

MODULE_RUST_EDITION := 2021
MODULE_CRATE_NAME := dice_aidl

# This AIDL module is currently configured to generate Rust target bindings
# exclusively, supporting VM-bound services.
MODULE_AIDL_LANGUAGE := rust

MODULE_AIDL_PACKAGE := android/trusty/dice

MODULE_AIDLS := \
    $(LOCAL_DIR)/$(MODULE_AIDL_PACKAGE)/IDice.aidl

include make/aidl.mk
