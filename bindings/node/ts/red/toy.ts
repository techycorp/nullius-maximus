// A toy geocoder for the red corpus, crates/nmax-negative/src/toy.rs's
// counterpart: one value per kind, and the subject GEO.
import { subject } from "../src/index.js";

export type Kind = "faithful" | "alwaysOk" | "alwaysZero" | "denied" | "down";

export type Geo = { readonly geocode: (address: string) => string };

const answer = (kind: Kind, address: string): string => {
  switch (kind) {
    case "faithful":
      return address === "nowhere" ? "ZERO_RESULTS" : "OK";
    case "alwaysOk":
      return "OK";
    case "alwaysZero":
      return "ZERO_RESULTS";
    case "denied":
      return "REQUEST_DENIED";
    case "down":
      throw new Error("connection refused");
  }
};

export const geo = (kind: Kind): Geo => ({ geocode: (address) => answer(kind, address) });

export const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("faithful"), unreachable: () => geo("down") });
