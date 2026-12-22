import { formatEmail } from "@demo/ui-kit";

export async function fetchUser(id: string) {
  const res = await fetch(`/api/users/${id}`);
  const user = await res.json();
  return { ...user, email: formatEmail(user.email) };
}

export async function createUser(email: string) {
  return fetch("/api/users", { method: "POST", body: JSON.stringify(email) });
}

/** The same path with a method nobody serves. */
export async function deleteUser(id: string) {
  return fetch(`/api/users/${id}`, { method: "DELETE" });
}

/** Two services answer `/health`: which one is unknown. */
export async function ping() {
  return fetch("/health");
}

export async function load(url: string) {
  return fetch(url);
}
