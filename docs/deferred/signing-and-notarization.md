# Signing, notarization and the disk image

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when the first release is prepared

## What is postponed

Signing the app with a Developer ID and the hardened runtime, notarizing it with Apple, building it universal (Apple
silicon and Intel in one bundle) and packing it in a disk image; and a bundle check that fails a build whose bundle
lacks the hardened runtime, carries entitlements it should not, imports a networking call, or does not pass a strict
signature verification.

## Why

A local development build needs none of it. A downloaded copy without a valid signature and notarization is refused or
warned about by macOS, and users must never be told to turn the system's checks off; so it is needed before the first
copy leaves the developer's Mac.

## What doing it needs

1. A Developer ID certificate and the notarization credentials, kept only in the repository's secrets, never in a file
   (`scripts/check-staged.ts` already refuses signing keys and certificates).
2. A second binary in the bundle, `Contents/MacOS/commander-control-bridge` (plan
   [029](../plans/029-agent-control/00-design.md)), signed with the hardened runtime and notarized with the app; the
   bundle check lists it and verifies it too.
3. `bundle.macOS` in `app/tauri/tauri.conf.json`: the signing identity, the hardened runtime, no entitlements unless a
   plan needs one; a test of that configuration.
4. A release build command for the universal target and the disk image, used by the
   [release workflow](./release-workflow.md).
5. A bundle check script run after every build: the runtime flag, the entitlements, the imported symbols (no socket,
   resolver or system networking call, see [`../restrictions/privacy.md`](../restrictions/privacy.md)), `codesign
   --verify --deep --strict` on the app and on the app inside the disk image.
6. A look at USB with the first signed build: that the hardened runtime lets the app open a phone without an entitlement
   (plan [023](../plans/023-android-devices/00-design.md), "Signing"; read in the system's documents, not tried). Two
   entitlements are not asked for. The one for USB devices is needed only by an app in the App Sandbox, and this app is
   in none. The one that takes a device away from its driver is for something the app never does: a phone that another
   program holds is shown as busy.
7. A look at the bundle's `Info.plist` in the first signed build: the build merges `app/tauri/Info.plist` into it, and
   the two reasons for the access to removable and network volumes (`NSRemovableVolumesUsageDescription`,
   `NSNetworkVolumesUsageDescription`) have to be there, and the signed bundle must keep them; macOS shows them when it
   asks (plan [022](../plans/022-volumes/00-design.md), "Privacy and access"). With that build, a look that macOS asks
   with them before the first folder of a stick and of a share is read, and that an eject, an unmount and a mount work
   without an entitlement (macOS's own calls ask for none; read in the system's documents, not tried signed).

How the reference project solved it, in general terms: an ad hoc signature for local builds, the Developer ID and
notarization for releases, and one check script run by the build itself, so CI fails on a bundle that would not pass.
