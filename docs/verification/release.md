# 0.9.0 local verification

The supported combination is Apple Silicon macOS and Cargo 1.100.1. See v0.9.0.md for canonical checks, installation, benchmark and clean index transcript. Each test pass covers 10 core and 5 project cases. The seeded corpus is one core test. Timings are single observations using scripts/bench on a fresh generated project, not comparative claims.

An additional local test installed the v0.8.0 archive then replaced it with v0.9.0 using scripts/install and each archive's recorded digest in a private temporary prefix. The executable reported both expected versions in sequence. After replacing its contents with the word tampered, uninstall refused the unknown executable and its contents remained unchanged.

Local archive SHA-256 at verification time was 692aef766ab2ca73baa871538750a231b1582617ec4a57b3f925ee0603a49577. Repacking can change archive metadata. Use the manifest and checksum generated alongside your own trusted build. No public signatures or download URLs exist.

Working tree checks found no former build engine references, tracked target or dist trees, private key headers or AWS access key patterns. These are limited checks. Review history, contact details and licensing before sharing. Other host and CI results remain unknown. See SECURITY.md for limitations.
