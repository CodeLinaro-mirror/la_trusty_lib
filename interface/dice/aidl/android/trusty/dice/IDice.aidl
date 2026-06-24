/*
 * Copyright (C) 2026 The Android Open Source Project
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

package android.trusty.dice;

/**
 * Interface for DICE services inside the Virtual Machine.
 * Exposes the DICE certificate chain and signing operations over RPC Binder.
 */
interface IDice {
    /**
     * Retrieves the DICE certificate chain.
     *
     * @return The CBOR-encoded DICE certificate chain.
     */
    byte[] getDiceChain();

    /**
     * Cryptographically signs data using the derived CDI_Leaf_Priv.
     *
     * The signature is generated over the payload `data` and the additional
     * authenticated data `aad`, and returned as a CBOR-encoded COSE_Sign1 message.
     *
     * @param data - The payload data to sign.
     * @param aad - Additional Authenticated Data (AAD). If no AAD is provided, an empty
     *             array must be passed.
     * @return A CBOR-encoded COSE_Sign1 structure containing the signature.
     */
    byte[] sign(in byte[] data, in byte[] aad);
}
