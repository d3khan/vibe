//! OpenMLS (RFC 9420) wrapper — E2E encryption for 1:1 and group chats (plan Section 3/8).
//!
//! Default build keeps a stub so `cargo check` stays fast; `--features mls`
//! compiles the real OpenMLS implementation (spike 2: two clients, 1:1 group,
//! encrypt/decrypt round-trip — see tests at the bottom).

#[derive(Debug, thiserror::Error)]
pub enum MlsError {
    #[error("mls feature not enabled — build with --features mls")]
    NotEnabled,
    #[error("mls error: {0}")]
    Other(String),
}

#[cfg(not(feature = "mls"))]
mod imp {
    use super::MlsError;

    pub struct MlsSession {
        pub group_id: Vec<u8>,
        pub epoch: u64,
    }

    impl MlsSession {
        pub fn create_group() -> Result<Self, MlsError> {
            Err(MlsError::NotEnabled)
        }
        pub fn encrypt(&mut self, _plaintext: &[u8]) -> Result<Vec<u8>, MlsError> {
            Err(MlsError::NotEnabled)
        }
        pub fn decrypt(&mut self, _ciphertext: &[u8]) -> Result<Vec<u8>, MlsError> {
            Err(MlsError::NotEnabled)
        }
        pub fn add_members(&mut self, _key_packages: &[Vec<u8>]) -> Result<Vec<u8>, MlsError> {
            Err(MlsError::NotEnabled)
        }
        pub fn export_state(&self) -> Vec<u8> {
            self.group_id.clone()
        }
    }
}

#[cfg(feature = "mls")]
mod imp {
    use super::MlsError;
    use openmls::prelude::*;
    use openmls_basic_credential::SignatureKeyPair;
    use openmls_rust_crypto::OpenMlsRustCrypto;

    fn err<E: std::fmt::Display>(e: E) -> MlsError {
        MlsError::Other(e.to_string())
    }

    /// One MLS client identity: crypto provider + signature key + credential.
    pub struct MlsClient {
        pub provider: OpenMlsRustCrypto,
        pub signer: SignatureKeyPair,
        pub credential: CredentialWithKey,
    }

    impl MlsClient {
        pub fn new(name: &str) -> Result<Self, MlsError> {
            let provider = OpenMlsRustCrypto::default();
            let signer = SignatureKeyPair::new(SignatureScheme::ED25519).map_err(err)?;
            signer.store(provider.storage()).map_err(err)?;
            let credential = Credential::new(CredentialType::Basic, name.as_bytes().to_vec());
            let credential = CredentialWithKey {
                credential,
                signature_key: signer.public().into(),
            };
            Ok(Self {
                provider,
                signer,
                credential,
            })
        }

        pub fn key_package(&self) -> Result<KeyPackage, MlsError> {
            Ok(KeyPackage::builder()
                .build(
                    Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519,
                    &self.provider,
                    &self.signer,
                    self.credential.clone(),
                )
                .map_err(err)?
                .key_package()
                .clone())
        }

        pub fn create_group(&self) -> Result<MlsGroup, MlsError> {
            let config = MlsGroupCreateConfig::builder()
                .ciphersuite(Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519)
                .build();
            MlsGroup::new(
                &self.provider,
                &self.signer,
                &config,
                self.credential.clone(),
            )
            .map_err(err)
        }

        /// Join a group from a `Welcome` (0.6 two-phase API: process the
        /// welcome into a `StagedWelcome`, turn it into a group, then merge
        /// the pending commit it carries).
        pub fn join_from_welcome(
            &self,
            welcome: MlsMessageOut,
            ratchet_tree: Option<RatchetTreeIn>,
        ) -> Result<MlsGroup, MlsError> {
            let welcome_bytes = welcome.to_bytes().map_err(err)?;
            let (mls_message_in, _) =
                MlsMessageIn::tls_deserialize_bytes(&welcome_bytes).map_err(err)?;
            let welcome = match mls_message_in.extract() {
                MlsMessageBodyIn::Welcome(w) => w,
                _ => return Err(MlsError::Other("not a welcome".into())),
            };
            let staged = StagedWelcome::new_from_welcome(
                &self.provider,
                &MlsGroupJoinConfig::default(),
                welcome,
                ratchet_tree,
            )
            .map_err(err)?;
            let mut group = staged.into_group(&self.provider).map_err(err)?;
            group.merge_pending_commit(&self.provider).map_err(err)?;
            Ok(group)
        }
    }

    /// A joined group session with encrypt/decrypt against the current epoch.
    pub struct MlsSession {
        pub group: MlsGroup,
        pub client: MlsClient,
    }

    impl MlsSession {
        pub fn group_id(&self) -> Vec<u8> {
            self.group.group_id().as_slice().to_vec()
        }

        pub fn epoch(&self) -> u64 {
            self.group.epoch().as_u64()
        }

        /// Add members by key package; returns (commit, welcome) to relay.
        pub fn add_members(
            &mut self,
            key_packages: &[KeyPackage],
        ) -> Result<(MlsMessageOut, MlsMessageOut), MlsError> {
            let (commit, welcome, _group_info) = self
                .group
                .add_members(&self.client.provider, &self.client.signer, key_packages)
                .map_err(err)?;
            self.group
                .merge_pending_commit(&self.client.provider)
                .map_err(err)?;
            Ok((commit, welcome))
        }

        pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, MlsError> {
            let msg = self
                .group
                .create_message(&self.client.provider, &self.client.signer, plaintext)
                .map_err(err)?;
            Ok(msg.to_bytes().map_err(err)?)
        }

        pub fn decrypt(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>, MlsError> {
            let (msg, _) = MlsMessageIn::tls_deserialize_bytes(ciphertext).map_err(err)?;
            let protocol = match msg.extract() {
                MlsMessageBodyIn::PublicMessage(pm) => ProtocolMessage::PublicMessage(pm),
                MlsMessageBodyIn::PrivateMessage(pm) => ProtocolMessage::PrivateMessage(pm),
                _ => return Err(MlsError::Other("not a transport message".into())),
            };
            let processed = self
                .group
                .process_message(&self.client.provider, protocol)
                .map_err(err)?;
            match processed.into_content() {
                ProcessedMessageContent::ApplicationMessage(app) => Ok(app.into_bytes()),
                other => Err(MlsError::Other(format!(
                    "expected application message, got {:?}",
                    std::mem::discriminant(&other)
                ))),
            }
        }

        pub fn export_state(&self) -> Vec<u8> {
            self.group_id()
        }
    }
}

pub use imp::MlsSession;

#[cfg(feature = "mls")]
pub use imp::MlsClient;

#[cfg(all(test, feature = "mls"))]
mod tests {
    use super::imp::*;
    use super::MlsSession;

    /// Spike 2 acceptance: 2 clients create a 1:1 group, encrypt "hello",
    /// decrypt on the other side, epoch advanced past 0.
    #[test]
    fn mls_two_party_roundtrip() {
        let alice = MlsClient::new("alice").unwrap();
        let bob = MlsClient::new("bob").unwrap();

        let mut alice_group = alice.create_group().unwrap();
        let bob_kp = bob.key_package().unwrap();
        let (commit, welcome, _info) = alice_group
            .add_members(&alice.provider, &alice.signer, &[bob_kp])
            .unwrap();
        alice_group.merge_pending_commit(&alice.provider).unwrap();

        let ratchet_tree = alice_group.export_ratchet_tree();
        let mut bob_group = bob
            .join_from_welcome(welcome, Some(ratchet_tree.into()))
            .unwrap();

        // alice -> bob
        let mut alice_sess = MlsSession {
            group: alice_group,
            client: alice,
        };
        let ct = alice_sess.encrypt(b"hello bob").unwrap();
        assert!(alice_sess.epoch() > 0);
        let pt = bob_group_decrypt(&mut bob_group, &bob, &ct);
        assert_eq!(pt, b"hello bob");

        // bob -> alice
        let ct2 = bob_encrypt(&mut bob_group, &bob, b"hi alice");
        let pt2 = alice_sess.decrypt(&ct2).unwrap();
        assert_eq!(pt2, b"hi alice");

        let _ = commit;
    }

    fn bob_encrypt(
        group: &mut openmls::prelude::MlsGroup,
        client: &MlsClient,
        pt: &[u8],
    ) -> Vec<u8> {
        group
            .create_message(&client.provider, &client.signer, pt)
            .unwrap()
            .to_bytes()
            .unwrap()
    }

    fn bob_group_decrypt(
        group: &mut openmls::prelude::MlsGroup,
        client: &MlsClient,
        ct: &[u8],
    ) -> Vec<u8> {
        use openmls::prelude::*;
        let (msg, _) = MlsMessageIn::tls_deserialize_bytes(ct).unwrap();
        let protocol: ProtocolMessage = msg.try_into().unwrap();
        let processed = group.process_message(&client.provider, protocol).unwrap();
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(app) => app.into_bytes(),
            _ => panic!("expected application message"),
        }
    }
}
