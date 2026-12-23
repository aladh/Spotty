# ADR 010: Direct AppKit ownership for dense browsing surfaces

Status: accepted on 2026-09-12. [ADR 011](ADR-011-rune-blood-desktop.md) supersedes AppKit and
SwiftUI ownership of the content hierarchy. The interaction, identity and verification rules still apply.

## Context

Dense playlist, catalog, sidebar, and queue surfaces need predictable occurrence selection,
scrolling, focus, hit targets, and update behavior. Depending on the internal AppKit hierarchy of
a SwiftUI List or Table makes these behaviors depend on structure Spotty does not own.
Native ownership is not a reason to substitute macOS default styling for Spotify's presentation.

## Decision

Own the important dense tables and their scroll containers directly with AppKit. `NSTableView`
owns row reuse, native selection, column sorting, keyboard handling, menus, and scrolling. SwiftUI
remains the composition and interactive leaf-content layer for headers, cards, and status.
Plain table metadata (dates, durations, play counts) uses native text labels with the same typography,
spacing, unavailable styling, and accessibility, avoiding a hosting tree per numeric or date cell.
Playlist header scrolling and its compact pinned header belong to the owned scroll container,
not an observer searching SwiftUI's private view hierarchy.

Use occurrence IDs for selection, context-menu targets, and updates. Display sorting and filtering
must preserve source order and duplicate occurrence identity. Relevant metadata changes update the
affected visible presentation; timing-only playback samples must not rebuild dense rows. Sidebar
folder expansion remains local; queue ordering remains the runtime's accepted ordering.

Apply the existing [Spotify visual contract](../../product/scope.md#visual-fidelity-and-interaction),
[playlist behavior](../../product/playlists.md), and [navigation contract](../../product/navigation.md)
to these native controls. Preserve dimensions, dark palette, artwork, typography, pointer regions,
hover/selected/current states, inactive-window readability, native focus, and accessibility. Native
selection and scrolling are implementation ownership choices, not approval for a product redesign.

Window-local route state restores playlist search, table sort, occurrence selection, and scroll
position on a retained revisit. Refresh and enrichment prune only identities that no longer exist
or are filtered out. Account replacement retires that interaction state.

Catalog controls receive a semantic `CatalogPlaybackAction` with explicit activation or restart
intent. Shared buttons derive availability, labels, glyph state, and dispatch from that value;
surface callers supply appearance. Runtime admission still revalidates the current account and
playback target. Native occurrence lists share the row-focus owner rather than adding surface-specific
responder bridges.

## Tradeoffs and verification

Direct ownership adds responsibility for cell reuse, row drawing, layout, accessibility,
tracking, and lifecycle cleanup. It removes reliance on undocumented ancestor discovery, but does
not by itself prove responsiveness or visual fidelity. Check the affected keyboard, VoiceOver,
hover, selected, focus, disabled, inactive, narrow, and resize behavior against the
same Spotify reference or established baseline.

The hosted surface contract suite exercises production controls, native input,
and attached native tables with one interaction matrix. Lower-level policy tests alone cannot
prove that a surface chose the right action or that its retained control still owns focus.

A diffable data source, row reuse, or fewer invalidations is not a frame-rate measurement. Any
performance claim requires a fresh optimized comparison with source/engine identity, workload,
window and display conditions, and separate rendering/input metrics. Keep historical experiments
in the [performance baseline](../performance-baseline.md) distinct from acceptance evidence.
