import axios from "axios";

const client = axios.create({ baseURL: "/billing" });

export default client;
