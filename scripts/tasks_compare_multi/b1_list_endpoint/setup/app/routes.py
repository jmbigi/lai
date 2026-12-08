from .models import User

USERS = [User(1, "ada"), User(2, "linus")]


def get_user(user_id):
    for user in USERS:
        if user.id == user_id:
            return user.to_dict()
    return None
