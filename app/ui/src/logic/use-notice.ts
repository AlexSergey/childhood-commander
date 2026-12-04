import { useI18n } from '../i18n';
import { useCore } from '../state/store';

/** The core's text of the last refusal or failed action, resolved. */
export const useNotice = (): null | string => {
  const notice = useCore((state) => state.notice);
  const { tText } = useI18n();

  return notice === null ? null : tText(notice);
};
