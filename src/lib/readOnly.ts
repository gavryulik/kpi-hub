import { createContext, useContext } from "react";

/** A subject in «Архів» is shown read-only: everything can be looked at, nothing changed. */
export const ReadOnly = createContext(false);
export const useReadOnly = () => useContext(ReadOnly);
