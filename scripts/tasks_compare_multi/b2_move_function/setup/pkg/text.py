def normalize(s):
    return " ".join(s.lower().split())


def slugify(s):
    return normalize(s).replace(" ", "-")
