/*
 * Copyright (C) 2019 The Android Open Source Project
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

#include <lib/tipc/tipc.h>
#include <lk/compiler.h>
#include <stddef.h>
#include <stdint.h>
#include <uapi/trusty_peer_id.h>
#include <uapi/trusty_uuid.h>

__BEGIN_CDECLS

/**
 * DOC: Theory of Operation
 *
 * This module implements TIPC service framework that supports
 * hosting multiple TIPC services within single applications in a
 * unified manner. The service set is semi-static, it can be instantiated
 * at runtime but individual services are not expected to terminate once
 * instantiated.
 *
 * An individual TIPC service consists of one or more TIPC ports that external
 * clients can connect to. All ports for the same service share the same set
 * of user provided ops (callbacks) that framework invokes to handle requests
 * in a uniform way.

 * Each port can be configured individually to accept connections only from
 * predefined set of clients identified by UUIDs.
 *
 * Each service can be configured to accept only limited number of connection
 * across all ports within service.
 *
 * It is expected that application would make the following sequence of calls:
 *
 *  - call tipc_hset_create function to create handle set
 *
 *  - allocate statically or dynamically and initialize one or more tipc_port
 *    structures describing set of ports related to particular services
 *
 *  - allocate statically or dynamically and initialize tipc_srv_ops struct
 *    containing pointers for service specific callbacks.
 *
 *  - call tipc_add_service to add service to service set. Multiple services
 *  can be added to the same service set.
 *
 *  - call tipc_run_event_loop to run them. This routine is not expected
 *  to return unless unrecoverable condition is encountered.
 */

/**
 * struct tipc_port_acl - tipc port ACL descriptor
 * @flags:       a combination of IPC_PORT_ALLOW_XXX_CONNECT flags that will be
 *               directly passed to underlying port_create call.
 * @uuid_num:    number of entries in an array pointed by @uuids field
 * @uuids:       pointer to array of pointers to uuids of apps allowed to
 * connect
 * @peer_id_num: number of entries in an array pointed by @peer_ids field
 * @peer_ids:    pointer to array of pointers to peer ids of apps allowed to
 *               connect
 * @extra_data:  pointer to extra data associated with this ACL structure, which
 *               can be used in application specific way.
 *
 * Note: @uuid_num and @peer_id_num can both be 0 to indicate that there is no
 * filtering by peer ID and connection from any client will be accepted. If
 * either @uuid_num or @peer_id_num is zero, their corresponding array will be
 * ignored and may be NULL.
 */
struct tipc_port_acl {
    uint32_t flags;
    uint32_t uuid_num;
    const struct uuid** uuids;
    uint32_t peer_id_num;
    const struct trusty_peer_id_sized** peer_ids;
    const void* extra_data;
};

/**
 * struct tipc_port - TIPC port descriptor
 * @name:          port name
 * @msg_max_size:  max message size supported
 * @msg_queue_len: max number of messages in queue
 * @acl:           pointer to &struct tipc_port_acl specifying ACL rules
 * @priv:          port specific private data
 *
 * Note: @acl is a required parameter for specifying any port even if
 * service does not require access control.
 */
struct tipc_port {
    const char* name;
    uint32_t msg_max_size;
    uint32_t msg_queue_len;
    const struct tipc_port_acl* acl;
    const void* priv;
};

/**
 * struct tipc_port_ctx - Handle to an opened tipc port.
 * Managed by the TIPC service framework.
 */
struct tipc_port_ctx;

/**
 * struct tipc_srv_ops - service specific ops (callbacks)
 * @on_connect:         is invoked when a new connection is established. Only
 *                      invoked when the connecting peer is identified by a
 *                      uuid.
 *                      Deprecated to allow a wider set of peer types; use
 *                      @on_connect_peer_id instead.
 * @on_connect_peer_id: is invoked when a new connection is established.
 * @on_message:         is invoked when a new message is available
 * @on_disconnect:      is invoked when the peer terminates connection
 * @on_channel_cleanup: is invoked to cleanup user allocated state
 *
 * The overall call flow is as follow:
 *
 * Upon receiving a connection request from client framework accepts it and
 * validates against configured ACL rules. If connection is allowed, the
 * framework allocates a channel tracking structure and invokes an optional
 * @on_connect callback if specified. The user who choose to implement this
 * callback can allocate its own tracking structure and return pointer to that
 * through @ctx_p parameter. After that this pointer will be associated with
 * particular channel and it will be passed to all other callbacks.
 *
 * Upon receiving a message directed to particular channel, a corresponding
 * @on_message callback is invoked so this message can be handled according
 * with application specific protocol. The @on_message call back is a
 * mandatory in this implementation.
 *
 * Upon receiving a disconnect request an optional @on_disconnect callback is
 * invoked to indicate that peer closed connection. At this point the channel
 * is still alive but in disconnected state, it will be closed by framework
 * after control returns from executing this callback.
 *
 * The @on_channel_cleanup callback is invoked by framework to give the user
 * a chance to release channel specific resources if allocated by
 * @on_connect callback, after the channel have been closed. This
 * callback is mandatory if the user implements @on_connect callback and
 * allocates per channel state.
 *
 * The @on_send_unblocked callback is invoked when a channel becomes unblocked
 * for sending after an earlier %ERR_NOT_ENOUGH_BUFFER error code returned
 * by tipc_send1() or ipc_send_msg().
 *
 * Note: an application implementing these callbacks MUST not close channel
 * received as @chan parameter directly, instead it should return an error
 * and the channel will be closed by the framework.
 *
 */
struct tipc_srv_ops {
    int (*on_connect)(const struct tipc_port* port,
                      handle_t chan,
                      const struct uuid* peer,
                      void** ctx_p);

    int (*on_connect_peer_id)(const struct tipc_port* port,
                              handle_t chan,
                              const struct trusty_peer_id* peer,
                              size_t peer_len,
                              void** ctx_p);

    int (*on_message)(const struct tipc_port* port, handle_t chan, void* ctx);

    void (*on_disconnect)(const struct tipc_port* port,
                          handle_t chan,
                          void* ctx);

    void (*on_channel_cleanup)(void* ctx);

    int (*on_send_unblocked)(const struct tipc_port* port,
                             handle_t chan,
                             void* ctx);
};

/**
 * tipc_add_service_ports() - Adds a new service to the service set (the same as
 * tipc_add_service() does), but also returns handles for the opened ports to
 * the caller.
 *
 * @hset:         pointer to handle set to add service to
 * @ports:        an array of &struct tipc_port describing ports for this
 *                service
 * @num_ports:    number of ports in array pointed by @ports
 * @max_chan_cnt: max number of active connections allowed for this service, 0
 *                for no limit.
 * @ops:          pointer to &struct tipc_srv_ops with service specific
 *                callbacks
 * @ports_out:   An array of length @num_ports. After a successful call,
 *               @ports_out[i] contains a handle for the opened port configured
 *               by ports[i].
 *
 * Note: the caller retain an ownership of structures pointed by @ports
 * parameters and should not modify these structures in any way after the
 * service has beed instantiated. Also, the caller is responsible for keeping
 * them alive while service is running. The same is true for handle set. In
 * addition, the caller should not invoke any direct operations on handle set
 * outside of API's provided by this framework.
 *
 * Return: 0 on success, negative error code otherwise
 */
int tipc_add_service_ports(struct tipc_hset* hset,
                           const struct tipc_port* ports,
                           uint32_t num_ports,
                           uint32_t max_chan_cnt,
                           const struct tipc_srv_ops* ops,
                           struct tipc_port_ctx** ports_out);

/**
 * tipc_add_service() - Adds a new service to the service set
 * @hset:         pointer to handle set to add service to
 * @ports:        an array of &struct tipc_port describing ports for this
 *                service
 * @num_ports:    number of ports in array pointed by @ports
 * @max_chan_cnt: max number of active connections allowed for this service, 0
 *                for no limit.
 * @ops:          pointer to &struct tipc_srv_ops with service specific
 *                callbacks
 *
 * Note: the caller retain an ownership of structures pointed by @ports
 * parameters and should not modify these structures in any way after the
 * service has been instantiated. Also, the caller is responsible for keeping
 * them alive while service is running. The same is true for handle set. In
 * addition, the caller should not invoke any direct operations on handle set
 * outside of API's provided by this framework.
 *
 * Return: 0 on success, negative error code otherwise
 */
static inline int tipc_add_service(struct tipc_hset* hset,
                                   const struct tipc_port* ports,
                                   uint32_t num_ports,
                                   uint32_t max_chan_cnt,
                                   const struct tipc_srv_ops* ops) {
    return tipc_add_service_ports(hset, ports, num_ports, max_chan_cnt, ops,
                                  NULL);
}

/**
 * tipc_add_connection() - Add a new connection for an existing port.
 * @port: The port to add a connection to.
 * @chan: Handle for the opened channel to connect on.
 * @peer: Identifier of the client to connect to.
 *
 * Return: 0 on success, negative error code otherwise
 */
int tipc_add_connection(struct tipc_port_ctx* port,
                        handle_t chan,
                        const struct trusty_peer_id* peer,
                        size_t peer_len);

/**
 * tipc_get_hset() - Get the handle set that manages an existing port.
 * @port: The port to get the managing handle set for.
 *
 * Return: A pointer to the handle set this port's service is running on.
 */
struct tipc_hset* tipc_get_hset(struct tipc_port_ctx* port);

/**
 * tipc_remove_service() - Shuts down a service.
 * @port: A handle to _one of_ the ports of the service to remove. (All other
 * ports for this service will also be closed.)
 *
 * Return: 0 on success, negative error code otherwise
 */
int tipc_remove_service(struct tipc_port_ctx* port);

__END_CDECLS
