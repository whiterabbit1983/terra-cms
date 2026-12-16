# Formatting, reusable templates and resource queries

Use these features in authored templates and chunks. Values are data, not a way to inject template code. Scalar output is HTML-escaped. See [the tag reference](tags.md) for existing syntax.

## 241 · Extend Unicode text and comparison modifiers

`ucfirst` uppercases the first Unicode scalar, `collapse` joins whitespace-separated words, `words` counts them and ``slice=`2,5` `` takes five scalars from zero-based position two. `startswith` and `endswith` feed `then` and `else`. No byte slicing or raw HTML.

## 242 · Format calendar dates and Unix times deterministically in UTC

``[[*event:date=`%d.%m.%Y %H:%M:%S`]]`` takes YYYY-MM-DD at midnight or signed Unix seconds. Empty input stays empty. Default %Y-%m-%d. Only the six shown tokens and %% are supported. Invalid dates and unknown tokens fail rendering; no implicit server timezone.

<!-- next -->
