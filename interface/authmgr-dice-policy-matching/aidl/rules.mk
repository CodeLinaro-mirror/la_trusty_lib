# Copyright (C) 2025 The Android Open Source Project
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
MODULE_CRATE_NAME := authmgr_dice_policy_matching_aidl

MODULE_AIDL_LANGUAGE := rust

MODULE_AIDL_PACKAGE := android/trusty/dice/policy/matching

MODULE_AIDLS := \
	$(LOCAL_DIR)/$(MODULE_AIDL_PACKAGE)/ClientMetaData.aidl \
	$(LOCAL_DIR)/$(MODULE_AIDL_PACKAGE)/Error.aidl \
	$(LOCAL_DIR)/$(MODULE_AIDL_PACKAGE)/IAuthMgrDICEPolicyMatching.aidl \
	$(LOCAL_DIR)/$(MODULE_AIDL_PACKAGE)/PolicyMatchingResult.aidl \

include make/aidl.mk
