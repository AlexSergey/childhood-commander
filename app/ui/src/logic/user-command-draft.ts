import type {
  Arg,
  FolderArg,
  Output,
  Placeholder,
  UserCommand,
  UserCommandDraft,
  UserCommandId,
} from '../ipc/bindings.generated';
import type { FolderChoice } from './models';

/** One argument as it is edited: a text, a placeholder or a placeholder that is asked. */
export type ArgDraft =
  | { readonly kind: 'asked'; readonly prompt: string }
  | { readonly kind: 'placeholder'; readonly placeholder: Placeholder }
  | { readonly kind: 'text'; readonly text: string };

/** The command being edited, every field as typed. */
export type CommandDraft = {
  readonly args: readonly ArgDraft[];
  readonly folderChoice: FolderChoice;
  readonly folderPath: string;
  readonly group: string;
  readonly id: null | UserCommandId;
  readonly name: string;
  readonly output: Output;
  readonly program: string;
};

export const emptyDraft: CommandDraft = {
  args: [],
  folderChoice: 'active-folder',
  folderPath: '',
  group: '',
  id: null,
  name: '',
  output: 'hidden',
  program: '',
};

const argDraftOf = (arg: Arg): ArgDraft => {
  if (arg.kind === 'literal') {
    return { kind: 'text', text: arg.text };
  }

  return arg.placeholder.kind === 'asked'
    ? { kind: 'asked', prompt: arg.placeholder.prompt }
    : { kind: 'placeholder', placeholder: arg.placeholder };
};

export const draftOf = (command: UserCommand): CommandDraft => ({
  args: command.args.map(argDraftOf),
  folderChoice: command.folder.kind,
  folderPath: command.folder.kind === 'fixed' ? command.folder.path : '',
  group: command.group ?? '',
  id: command.id,
  name: command.name,
  output: command.output,
  program: command.program,
});

/** The argument a placeholder adds: an asked one starts with an empty question. */
export const argOfPlaceholder = (placeholder: Placeholder): ArgDraft =>
  placeholder.kind === 'asked' ? { kind: 'asked', prompt: '' } : { kind: 'placeholder', placeholder };

const argOf = (arg: ArgDraft): Arg => {
  switch (arg.kind) {
    case 'asked': {
      return { kind: 'placeholder', placeholder: { kind: 'asked', prompt: arg.prompt } };
    }
    case 'placeholder': {
      return { kind: 'placeholder', placeholder: arg.placeholder };
    }
    case 'text': {
      return { kind: 'literal', text: arg.text };
    }
  }
};

const folderOf = (draft: CommandDraft): FolderArg =>
  draft.folderChoice === 'fixed' ? { kind: 'fixed', path: draft.folderPath } : { kind: draft.folderChoice };

/** The draft as the core takes it; the core checks every field. */
export const commandOf = (draft: CommandDraft): UserCommandDraft => ({
  args: draft.args.map(argOf),
  folder: folderOf(draft),
  group: draft.group === '' ? null : draft.group,
  id: draft.id,
  name: draft.name,
  output: draft.output,
  program: draft.program,
});
