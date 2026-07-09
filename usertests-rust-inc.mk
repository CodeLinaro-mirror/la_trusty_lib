# Copyright (C) 2022 The Android Open Source Project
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

TRUSTY_BUILTIN_USER_TASKS += \
	trusty/user/base/lib/service_manager/tests/fake_accessor \
	trusty/user/base/lib/service_manager/tests/test_service \

# TRUSTY_BUILTIN_USER_TASKS += \
#  	trusty/user/base/lib/service_manager/tests/test_service \

TRUSTY_RUST_USER_TESTS += \
	packages/modules/Virtualization/libs/dice/open_dice/tests \
	trusty/user/base/experimental/lib/dmaimporter/rust \
	trusty/user/base/lib/hwkey/rust \
	trusty/user/base/lib/hwbcc/rust \
	trusty/user/base/lib/hwwsk/rust \
	trusty/user/base/lib/pvmdice \
	trusty/user/base/lib/storage/rust \
	trusty/user/base/lib/service_manager/tests \
	trusty/user/base/lib/tipc/rust \
	trusty/kernel/lib/shared/android_firmware \
