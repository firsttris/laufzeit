import type { HandleClientError } from "@sveltejs/kit/hooks";
import { backendError } from "#lib/i18n/index.svelte.ts";

/** Says what went wrong instead of "Internal Error": there's no server whose details to keep secret. */
export const handleError: HandleClientError = ({ error }) => {
  console.error(error);
  return { message: backendError(error) };
};
