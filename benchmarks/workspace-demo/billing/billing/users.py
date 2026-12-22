import grpc
import requests

from users.v1 import users_pb2, users_pb2_grpc

API = "http://api.demo.test"


def user_email(user_id: str) -> str:
    channel = grpc.insecure_channel("api:9090")
    stub = users_pb2_grpc.UserServiceStub(channel)
    return stub.GetUser(users_pb2.GetUserRequest(id=user_id)).email


def user_over_http(user_id: str) -> dict:
    return requests.get(f"{API}/api/users/{user_id}").json()


def github_user(login: str) -> dict:
    """Another host with a path that looks like ours."""
    return requests.get(f"https://api.github.com/api/users/{login}").json()
