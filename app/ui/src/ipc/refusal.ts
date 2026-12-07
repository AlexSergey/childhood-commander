import type { FieldProblem, Refusal, Text } from './bindings.generated';

const INTERNAL_TEXT: Text = { args: {}, key: 'core.error.internal' };

/** A command the core refused, with the core's code and text; any other failure is `internal`. */
export class CommandRefused extends Error {
  readonly refusal: Refusal;

  constructor(refusal: Refusal) {
    super(`${refusal.code}: ${refusal.text.key}`);
    this.name = 'CommandRefused';
    this.refusal = refusal;
  }
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null;

const isRefusal = (value: unknown): value is Refusal =>
  isRecord(value) && typeof value.code === 'string' && isRecord(value.text) && typeof value.text.key === 'string';

const fieldsOf = (rejection: Record<string, unknown>): FieldProblem[] =>
  Array.isArray(rejection.fields) ? (rejection.fields as FieldProblem[]) : [];

/**
 * What a rejected command carried: the core's refusal as it is (its `fields` when they are an array, else none),
 * anything else as an `internal` refusal.
 */
export const asRefusal = (rejection: unknown): Refusal =>
  isRefusal(rejection)
    ? { code: rejection.code, fields: fieldsOf(rejection), text: rejection.text }
    : { code: 'internal', fields: [], text: INTERNAL_TEXT };
