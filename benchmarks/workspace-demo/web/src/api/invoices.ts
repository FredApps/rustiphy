import client from "./client";

export async function fetchInvoice(id: string) {
  const { data } = await client.get(`/invoices/${id}`);
  return data;
}
