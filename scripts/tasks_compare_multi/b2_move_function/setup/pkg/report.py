from .text import normalize


def make_report(title, body):
    return f"{normalize(title)}: {normalize(body)}"
