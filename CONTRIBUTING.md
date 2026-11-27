# Contributing to Hitos

Thank you for helping. Hitos is created and maintained by Henry Rasenack (<info@hitos.org>).

## Licensing of contributions

Hitos is distributed under the Business Source License 1.1 (code) and CC BY 4.0 (specification, schemas, conformance suite and agent contract). See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

So that the project can keep this model, including commercial licenses and the automatic change to Apache-2.0, every contribution is accepted under these terms:

- You license your contribution to Henry Rasenack and to every recipient of Hitos under the **Apache License 2.0** (for code) or **CC BY 4.0** (for the specification, schemas, conformance cases and agent contract).
- You agree that your contribution may be distributed as part of Hitos under the project's licenses, including the Business Source License and commercial licenses.
- You certify the [Developer Certificate of Origin 1.1](https://developercertificate.org/): you wrote the contribution or otherwise have the right to submit it under these terms.

Sign every commit to confirm this:

```
git commit -s
```

This adds `Signed-off-by: Your Name <your@email>` to the commit message. Pull requests without it cannot be merged.

## Rules of the project

- **Spec and code match.** A change to a calculation rule updates `spec/` and the code together.
- **Every new calculation rule has a case in `conformance/`**, with the expected result worked out by hand.
- **No user-visible text is hard-coded.** It goes in the catalog of its component with English, Spanish and German translations. The `.hitos` format and the `HIT-` codes are not translated.
- **Agents read and propose; they never write to the plan.** Every proposal is recalculated by the engine before it is shown.
- **The viewer implements no scheduling rules**; it asks the engine.
- **Provider neutrality.** No AI provider is privileged over another.
- Code comments are in English.

## Before you open a pull request

```
cargo test --workspace
bash scripts/build-npm.sh --test
```

Keep pull requests small and focused, and describe what changes for the user.

## Reporting bugs and security issues

Open an issue for bugs. For security issues, follow [`SECURITY.md`](SECURITY.md) instead.
