# Image library

Images under /media are public. Organization and metadata are manager features, not visitor access controls. Use protected attachments for private material.

## 196 · Organize library navigation into nested virtual folders

Administrators create and remove empty folders through POST /admin/media. All signed-in managers can list them. Paths are case-sensitive, up to 8 levels, 256 folders and 512 bytes. No filesystem directories or page edits are involved.

## 197 · Move selected images without changing their public addresses

Select 1–50 files then choose the destination folder or root. Moves are atomic and audited. Invalid IDs roll back the batch; folders with images cannot be removed.

## 198 · Classify media with tags and category labels

Administrators can replace tags on up to 50 images. Use category:value labels, for example color:red. Tags are case-insensitively unique per image, up to 16 labels of 80 bytes. Empty arrays clear tags.

## 199 · Filter media by text, folder subtree, category and format

Client-side filters intersect all search terms, folder subtree, tag and MIME type. Hidden selections are cleared. The destination folder selector for moves is independent of the browsing filter.

## 200 · Track batch uploads with progress, cancellation and individual results

Select or drop up to 100 images, at most 1 MB each. The queue uploads sequentially and shows processed file count, not network bytes. Stop affects pending items only. Completed files remain saved even if another fails. Expand the report to inspect errors.

## 201 · Patch captions, credits and default alt text in one transaction

Only checked fields change. Explicit empty strings clear values. The limits are 2048 bytes for caption, 256 for credit and 512 for alt. Existing document content and the original file are untouched.

## 202 · Crop a visual selection into an independent image

Administrators can drag a rectangle or enter pixel coordinates, review the result and save a separate static PNG through the existing upload validator. Browser canvas output is capped at four megapixels and the server still checks the 1 MB limit. Animated images produce a single frame. Focal crop presets remain independent.

## 203 · Rotate and mirror cropped copies without touching originals

Rotate clockwise in 90 degree increments, then reflect along the displayed axes. Reset preserves the selected input rectangle. A fresh canvas transformation is calculated from the source for every change.

## 204 · Scale image copies and control JPEG export quality

Limit the longer edge to 1–8192 pixels with no enlargement. Output must fit four megapixels. PNG retains transparency; JPEG composites onto white at browser encoder quality 1–100. The preview shows geometry, not compression artifacts.

## 205 · Select smaller full-size WebP variants automatically on upload

The optional /media/ID/optimized URL returns lossless WebP when an existing candidate has the original pixel dimensions and fewer bytes. Otherwise it serves the original, including legacy files. Original URLs and upload semantics are unchanged. Metadata such as EXIF is not copied into derivatives.

## 206 · Add responsive WebP sources to visual image blocks

Opt in on a chosen image block to store up to three ascending widths from its library record. The renderer emits picture, sizes=100vw and a lazy original fallback. Only numeric widths up to 1440 are accepted. Existing blocks keep the old markup. Imported values are syntax checked, not proof of available files.

## 207 · Find byte-identical originals with bounded legacy fingerprinting

Administrators can group original files by SHA-256. New uploads store digests immediately. The first report fills missing legacy digests 16 images per request. Similar-looking or re-encoded images need not match. The report never deletes or merges files.

## 208 · Trace image usage through pages, chunks, settings and shared blocks

The administrator usage report follows the reverse dependency graph in the current workspace, including unsaved edits. A shared set may affect any page using its field. These are conservative candidates, not proof of actual rendering or absence of links. Filter to see the first 200 matches.

## 209 · Replace originals and rebuild derivatives atomically at stable URLs

Administrators review a different same-format file, then confirm a digest bound to both originals, focus, presets and ID. Changes that lose an existing WebP width are refused. The upload hook runs before committing the replacement. Name, folder and metadata remain; focal crops, thumbnails and responsive variants are regenerated together. No binary history: back up before replacing. External caches may need purging.

<!-- next -->
