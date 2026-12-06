import en from '../locales/en.json' with { type: 'json' };

/** Every key of the UI's own English dictionary, and the base of every `.one` / `.other` pair. */
export type UiKey = keyof typeof en | PluralBase<keyof typeof en>;

type PluralBase<K> = K extends `${infer B}.${'one' | 'other'}` ? B : never;
