/*
 * Copyright (C) 2015 The Android Open Source Project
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

#pragma once

#include <stdint.h>

/* Expected limits: should be in sync with kernel settings */
#define USER_BASE_HANDLE 1000  /* first user handle id */
#define MAX_USER_HANDLES IPC_MAX_HANDLES
#define MAX_PORT_PATH_LEN 64   /* max length of port path name   */
#define MAX_PORT_BUF_NUM 32    /* max number of per port buffers */
#define MAX_PORT_BUF_SIZE 4096 /* max size of per port buffer    */

#define FIRST_FREE_HANDLE (3)

#define MSEC 1000000ULL
#define SRV_PATH_BASE "com.android.ipc-unittest"

/**
 * struct tipc_test_connect_msg - Message to be sent to the connect service.
 * @start_port_index: The starting port index for the service to connect back
 *                    to, inclusive.
 * @end_port_index: The ending port index for the service to connect back to,
 *                  inclusive.
 *
 * This message is used by the accept tests to tell the connect service which
 * ports to connect back to. If the client closes the channel before sending the
 * message, the connect service will fall back to the old behavior and connect
 * to the hardcoded port range FIRST_FREE_HANDLE to MAX_USER_HANDLES - 1.
 */
struct tipc_test_connect_msg {
    uint32_t start_port_index;
    uint32_t end_port_index;
};

#include <trusty_log.h>
