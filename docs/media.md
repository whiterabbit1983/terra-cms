# Image library

[Archive storage and retention](scaling.md): new archived originals share verified binary data, while older inline versions remain readable. By default all versions are retained. The optional TERRA_MEDIA_KEEP policy removes older versions on the next confirmed replacement or restore. The history view's 50-row limit is independent of retention.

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

Administrators review a different same-format file, then confirm a digest bound to both originals, focus, presets and ID. Changes that lose an existing WebP width are refused. The upload hook runs before committing the replacement. Name, folder and metadata remain; focal crops, thumbnails and responsive variants are regenerated together. Each confirmed replacement archives the previous original. Back up before replacing. External caches may need purging.

## 210 · Verify media workflows and measure upload and crop operations

### Reproduction

Use an isolated installation, Python with Pillow and Requests, and the [Firefox prerequisites](review-180.md). From the repository root:

```sh
cargo build --locked
python3 tests/media.py
node tests/media.mjs
python3 tests/browser.py --library
cargo build --release --locked
python3 tests/media_scale.py
```

The HTTP fixture uses a temporary SQLite installation unless explicitly given an **empty disposable** PostgreSQL database through TERRA_TEST_DATABASE_URL. It exercises permissions, folder validation, invalid batches, preserved originals, public responsive rendering, corrupted width lists, duplicate detection, modified approvals, focus changes, stale plans, regenerated crops, restart and cleanup. The browser test uses a mixed upload queue, checks transformed pixel colors, saves a resized JPEG, patches a caption and confirms replacement through the manager.

### Local measurements

One optimized build at c7ab0a8, one fresh SQLite writer on loopback, one authenticated session. Five sequential uploads of the same synthetic striped JPEG per size, each followed by a focus crop generating square and wide PNG variants. Timed from Python around the HTTP request, including JSON transport and database work. The sample was generated and Base64-encoded before timing. The original and wide derivative were fetched separately for checks. [Raw timings](media-210.json).

| Input pixels | JPEG bytes | Median upload, ms | Median crop, ms |
| --- | ---: | ---: | ---: |
| 480 × 320 | 6680 | 35.36 | 21.21 |
| 1200 × 800 | 38286 | 210.57 | 101.48 |
| 2400 × 1600 | 150610 | 453.45 | 237.31 |

The final list of 15 images took 5.47 ms and duplicate grouping with existing fingerprints took 4.16 ms, finding three groups of five. These single observations do not measure large collections or legacy fingerprint backfill. The machine was shared with other tests. Results are not a production throughput estimate, comparison against MODX, or proof of a performance improvement.

### Operating boundaries

- Library folders, categories and metadata are not private storage or individual access policies.
- Administrators manage metadata and replacements. Ordinary uploads retain the existing upload permission checks. All images still have public numeric URLs.
- The main library pages by descending ID, 50 at a time. Search across the library first; the folder, tag and MIME selectors narrow only the visible page. Bulk selection does not cross pages. Legacy list consumers may still load all metadata.
- Trust the usage report as a review aid only. Replacing a file bypasses page approval and changes all consumers. Do not mix the manager's writer with external database edits.
- The media editor generates a new copy, not a reversible edit stack. Administrators can use **Версии файла** to restore an archived original for a still-existing image after [review](storage.md). The most recent 50 versions are listed. Current metadata is retained. Deletion is not reversible here and does not erase the archive.
