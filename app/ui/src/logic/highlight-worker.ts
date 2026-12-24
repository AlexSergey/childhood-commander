// The worker of the colours of a source text: a parser cannot be stopped inside a step, a worker can be ended.
import { type CodeRequest, createHighlighter } from './highlighter';

// An older parser names in a warning each kind of word it does not know: it is no fault of the app's.
// eslint-disable-next-line no-console -- nothing of ours is said in it
console.warn = (): void => undefined;

const highlighter = createHighlighter((runs) => {
  postMessage(runs);
});

addEventListener('message', ({ data }: MessageEvent<CodeRequest>) => {
  highlighter(data);
});
