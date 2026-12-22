import gql from "graphql-tag";
import { Badge } from "@demo/ui-kit";
import { fetchUser } from "./api/users";

/** Same name as a component other repositories could own. */
export interface User {
  id: string;
}

export const PROFILE = gql`
  query Profile($id: ID!) {
    user(id: $id) {
      id
      email
    }
  }
`;

export async function renderProfile(user: User) {
  const { email } = await fetchUser(user.id);
  return new Badge(email).render();
}
