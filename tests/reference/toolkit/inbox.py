from .media import endpoint

endpoint("submission.list", "inbox", "offset:i ?form ?unread:b")
endpoint("submission.export", "inbox", "offset:i ?form ?unread:b", "sensitive")
endpoint("submission.read", "inbox", "id", "write")
endpoint("submission.delete", "inbox", "id", "sensitive")
endpoint("comment.list", "comments", "offset:i public:b")
endpoint("comment.approve", "comments", "id", "sensitive")
endpoint("comment.delete", "comments", "id", "sensitive")
endpoint("delivery.list", "deliveries")
endpoint("delivery.summary", "deliveries")
endpoint("delivery.discard", "deliveries", "id", "sensitive")
endpoint("delivery.retry", "deliveries", "id", "sensitive")
