from .registry import register


class _BaseHandler:
    def __init__(self, events=[]):
        self.events = events

    def handle(self, event):
        self.events.append(event)
        return f"{self.prefix}:{event}"


@register("email")
class EmailHandler(_BaseHandler):
    prefix = "email"


@register("sms")
class SmsHandler(_BaseHandler):
    prefix = "sms"
