import en from '../locales/en.json' with { type: 'json' };

/** Every key of the UI's own English dictionary. */
export type UiKey = keyof typeof en;
