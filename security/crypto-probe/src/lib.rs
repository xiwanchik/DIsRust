//! Isolated compatibility tests for the proposed MLS crypto migration.
//! No application code, network activity or account credentials.

#[cfg(test)]
mod tests {
    use hex_literal::hex;
    use p256::{
        ecdsa::{signature::{Signer, Verifier}, Signature, SigningKey, VerifyingKey},
        elliptic_curve::Generate,
    };
    use hpke_rs::{Hpke, Mode, hpke_types::{AeadAlgorithm, KdfAlgorithm, KemAlgorithm}};
    use hpke_rs_rust_crypto::HpkeRustCrypto;

    #[test]
    fn p256_rfc6979_and_der_wire_format() {
        // RFC 6979 A.2.5. This public test key is never used outside the test.
        let sk = SigningKey::from_slice(&hex!(
            "c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721"
        )).unwrap();
        let sig: Signature = sk.sign(b"sample");
        assert_eq!(sig.to_bytes().as_slice(), &hex!(
            "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716
             f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8"
        ));
        let public = sk.verifying_key().to_sec1_point(false);
        assert_eq!(public.as_bytes().len(), 65);
        assert_eq!(public.as_bytes()[0], 4);
        let vk = VerifyingKey::from_sec1_bytes(public.as_bytes()).unwrap();
        let der = sig.to_der();
        let decoded = Signature::from_der(der.as_bytes()).unwrap();
        vk.verify(b"sample", &decoded).unwrap();
        assert!(vk.verify(b"tampered", &decoded).is_err());
    }

    #[test]
    fn p256_fresh_keys_and_raw_roundtrip() {
        let sk = SigningKey::generate();
        let second = SigningKey::generate();
        assert_ne!(sk.to_bytes(), second.to_bytes());
        let decoded = SigningKey::from_slice(sk.to_bytes().as_slice()).unwrap();
        let sig: Signature = decoded.sign(b"synthetic MLS credential");
        sk.verifying_key().verify(b"synthetic MLS credential", &sig).unwrap();
    }

    #[test]
    fn ed25519_rfc8032_vector_one() {
        // RFC 8032 section 7.1, TEST 1 (empty message).
        let sk = ed25519_dalek::SigningKey::from_bytes(&hex!(
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"
        ));
        assert_eq!(sk.verifying_key().to_bytes(), hex!(
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
        ));
        let sig: ed25519_dalek::Signature = sk.sign(b"");
        assert_eq!(sig.to_bytes(), hex!(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155
             5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
        ));
        sk.verifying_key().verify_strict(b"", &sig).unwrap();
        assert!(sk.verifying_key().verify_strict(b"tampered", &sig).is_err());
    }

    fn hpke() -> Hpke<HpkeRustCrypto> {
        Hpke::new(Mode::Base, KemAlgorithm::DhKemP256,
                  KdfAlgorithm::HkdfSha256, AeadAlgorithm::Aes128Gcm)
    }

    #[test]
    fn hpke_rfc9180_p256_receiver_and_key_derivation() {
        // RFC 9180 A.3.1, A.3.1.1, A.3.1.2: exact DAVE HPKE suite.
        let hpke = hpke();
        let (sk, pk) = hpke.derive_key_pair(&hex!(
            "668b37171f1072f3cf12ea8a236a45df23fc13b82af3609ad1e354f6ef817550"
        )).unwrap().into_keys();
        assert_eq!(sk.as_slice(), &hex!(
            "f3ce7fdae57e1a310d87f1ebbde6f328be0a99cdbcadf4d6589cf29de4b8ffd2"
        ));
        assert_eq!(pk.as_slice(), &hex!(
            "04fe8c19ce0905191ebc298a9245792531f26f0cece2460639e8bc39cb7f70
             6a826a779b4cf969b8a0e539c7f62fb3d30ad6aa8f80e30f1d128aafd68a2ce72ea0"
        ));
        let enc = hex!(
            "04a92719c6195d5085104f469a8b9814d5838ff72b60501e2c4466e5e67b32
             5ac98536d7b61a1af4b78e5b7f951c0900be863c403ce65c9bfcb9382657222d18c4"
        );
        let info = hex!("4f6465206f6e2061204772656369616e2055726e");
        let aad = hex!("436f756e742d30");
        let ct = hex!(
            "5ad590bb8baa577f8619db35a36311226a896e7342a6d836d8b7bcd2f20b6c7f
             9076ac232e3ab2523f39513434"
        );
        let mut rx = hpke.setup_receiver(&enc, &sk, &info, None, None, None).unwrap();
        assert_eq!(rx.export(b"", 32).unwrap(), hex!(
            "5e9bc3d236e1911d95e65b576a8a86d478fb827e8bdfe77b741b289890490d4d"
        ));
        assert_eq!(rx.open(&aad, &ct).unwrap(), b"Beauty is truth, truth beauty");
        let mut damaged = ct;
        damaged[0] ^= 1;
        assert!(hpke.open(&enc, &sk, &info, &aad, &damaged, None, None, None).is_err());
    }

    #[test]
    fn hpke_fresh_sender_receiver_and_export() {
        let mut hpke = hpke();
        let (sk, pk) = hpke.generate_key_pair().unwrap().into_keys();
        let (enc, mut tx) = hpke.setup_sender(&pk, b"DIsRust synthetic", None, None, None).unwrap();
        let mut rx = hpke.setup_receiver(&enc, &sk, b"DIsRust synthetic", None, None, None).unwrap();
        assert_eq!(tx.export(b"test", 32).unwrap(), rx.export(b"test", 32).unwrap());
        for packet in [b"one".as_slice(), b"two".as_slice()] {
            let ct = tx.seal(b"aad", packet).unwrap();
            assert_eq!(rx.open(b"aad", &ct).unwrap(), packet);
        }
    }
}
