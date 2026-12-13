import type { QuestionBodyModel } from '../logic/models';

/** The ids of a question's notes in their order, made of `id`: each note has its own, and the dialog is described by
 * them all. */
export const noteIds = (body: QuestionBodyModel, id: string): readonly string[] =>
  body.kind === 'delete' || body.kind === 'notes' || body.kind === 'transfer'
    ? body.notes.map((_, index) => `${id}-${index}`)
    : [];
