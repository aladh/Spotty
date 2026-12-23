# ADR 011 — Rune and Blood desktop

Accepted on 2026-12-23. This replaces the content toolkit in
[ADR 010](ADR-010-native-dense-surfaces.md) and the local packaging toolchain assumption
in [ADR 006](ADR-006-prebuilt-playback-engine.md).

## Context

The desktop needs one owner for hit testing, accessibility, text entry, menus, selection and
virtual scrolling. Playback and credentials already have an independent lifetime in the
[headless runtime](ADR-008-headless-session-runtime.md). A UI rewrite should preserve the
runtime’s account fences and the existing playback artifact.

## Decision

Rune owns the native macOS window, menus, accessibility tree, input and painting. Blood owns
window history, filtering, ordering, occurrence selection and transport intent. Use Blood’s
native UI packages for text measurement, contrast and delayed input validation. Sharing
window ownership across two hosts would split the responder chain. It would also require
bridging secondary clicks and keyboard focus between two event loops.

Swift starts the service host and loads the signed renderer from the bundle. The in-process
bridge borrows buffers for one call. It carries typed presentation data, pixels and user
intent. Credentials, raw engine events and command permits stay with the existing services.
A menu or gesture can outlive its target. Check its displayed identities before dispatch,
then re-resolve account, session, player and relevant occurrence or version at the store.
A clock sample can update the progress drawing independently of a catalog publication.

Local packaging uses a separate Cargo project and pinned Blood compiler. The release signing
job takes the renderer built for its commit. Both consume the same pinned playback XCFramework.
Keep the prior SwiftUI scene available to isolated tests and comparisons only. A missing or
incompatible renderer stops startup before the live session starts.

## Tradeoffs and verification

The native boundary adds serialization cost and a second dependency graph to review. Large
catalog publications, picture caches and accessibility across offscreen rows deserve direct
measurement. The [desktop guide](../../../Desktop/README.md) describes the ABI tests,
synthetic input tests and controlled measurements. Existing SwiftUI interaction tests remain
reference evidence. They cannot qualify Rune’s UI or prove native assistive technology behavior.
Revisit the boundary if measured encoding delay or duplicated catalog storage dominates a
representative workload. Keep the [visual contract](../../product/scope.md#visual-fidelity-and-interaction)
and playback safety rules independent of the implementation.
