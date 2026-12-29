import { pressed } from "../methods";
import type { Family } from "./family";

export const tending: Family = ({ id }, hand) => pressed(id, ["tasks.update", "tasks.close"], hand);
