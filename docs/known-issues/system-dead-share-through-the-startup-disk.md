# A dead share reached through the startup disk has no limit

**Status:** open · **Updated:** 2026-12-15

## Symptom

A network volume whose server went away is refused after five seconds on its own tab. Reached by a path of the startup
disk's zone, as `/Volumes/SHARE` or through a link into it, it is not: the panel stays loading until macOS gives up,
each new try leaves one more `commander-listing` thread, and an operation that names such a path is not refused as one
on a volume that does not answer. Listing `/Volumes` itself may wait too, as each mount point in it is looked at. Read
in the code, not reproduced.

The panel can still open another folder, and nothing is lost: an operation on such a path waits or fails with the
system's error.

The same holds wherever a path of the startup disk's zone is looked at below a mount point (plan 022, read in the code):

- The look of the operations' walk at a folder that may be another volume's mount point (`is_its_mount_point`,
  `crates/system/src/local_volumes.rs`, a `statfs` and an `lstat`) has no limit, nor has the open through which the
  walk lists each folder. A folder that is an automount trigger (a share the system mounts when it is opened, inside a
  user's folder) is mounted by that open, which may wait for the network.
- A volume's folder shown through the startup disk's zone is not counted as a reader of that volume: an eject of it is
  not refused as in use (`zone-in-use`), and that listing is not let go before the eject; macOS refuses the eject for
  what is open, in its own words.

Go to folder asks the disk for a path's real one first, so a folder of a volume typed through a link is listed in that
volume's own zone, with its limit; the question itself (`real_path`) has none.

## Cause

The limit and the state `NotAnswering` belong to a zone (`LimitedSource`, `LocalZones::source`, `refused_by_zones`), and
a zone is found by its key, not by the path that is read. A path below `/Volumes` in the startup disk's zone is read by
`LocalFolderSource`, without a limit, as a disk on a cable may need ten seconds to wake.

## What was tried

Nothing yet. It was so before the limit was built (plan 022, step 03/03).

## Options left

- Choose the source by the mounted volume with the longest root above the path, not by the zone's key. A link into a
  share is still not seen without reading it.
- Open such a folder in the volume's own zone.
- Give every disk a limit, far longer than the ten seconds of a sleeping one.
