class Failure(RuntimeError):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def http_error(status):
    return Failure(
        {
            401: "UNAUTHENTICATED",
            403: "FORBIDDEN",
            404: "NOT_FOUND",
            409: "VERSION_CONFLICT",
            413: "TOO_LARGE",
            422: "VALIDATION_FAILED",
            423: "LOCKED",
            429: "RATE_LIMIT",
        }.get(status, "HTTP_ERROR"),
        f"Manager HTTP {status}",
    )
