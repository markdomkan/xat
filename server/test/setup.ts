import { afterAll, afterEach } from "bun:test";
import { reset, stop } from "./server";

afterEach(reset);
afterAll(stop);
