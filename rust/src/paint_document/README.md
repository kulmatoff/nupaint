# Document data

layers manages layer operations, pixels reads and writes regions, composite combines layers and thumbnail builds previews. history restores transactions and revisions. project reads and writes GDPAINT files.

Wrap a new edit in begin_action and commit_action. Use cancel_action on failure. Include undoable data in State. For persistent changes update both project encoding and decoding, validate sizes, handle earlier versions and add a round trip test. Revisions are session local.
