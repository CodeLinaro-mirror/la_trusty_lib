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

MODULE_SRCS := $(LOCAL_DIR)/src/lib.rs

MODULE_CRATE_NAME := dma_mem_importer

MODULE_LIBRARY_DEPS += \
	trusty/user/base/experimental/interface/dmaimporter \
	trusty/user/base/lib/tipc/rust \
	trusty/user/base/lib/trusty-std \

MODULE_BINDGEN_ALLOW_FUNCTIONS :=

MODULE_BINDGEN_ALLOW_TYPES := \
	struct dmaimporter_res \
	struct dmaimporter_req \


MODULE_BINDGEN_ALLOW_VARS := \
	DMAIMPORTER_PORT \
	MAX_DMAIMPORTER_MSG_SIZE \
	MAP_IPA \
	RELEASE_IPA \
	MEMORY_RANGE_TYPE \
	DMA_IMPORTER_UNRECOVERABLE_ERROR \
	HYPERVISOR_OPERATION_ERROR \
	HOST_ACCESSIBLE_BUFFER \
	SECURE_DISPLAY_FRAME_BUFFER \
	SECURE_VIDEO_DECODER_INPUT \

MODULE_BINDGEN_FLAGS += --with-derive-custom-struct=.*=zerocopy::FromBytes,zerocopy::IntoBytes,zerocopy::Immutable,zerocopy::KnownLayout

MODULE_BINDGEN_SRC_HEADER := $(LOCAL_DIR)/bindings_dma_importer.h

MODULE_RUST_USE_CLIPPY := true

MODULE_RUST_TESTS := true

MANIFEST := $(LOCAL_DIR)/manifest.json

include make/library.mk
