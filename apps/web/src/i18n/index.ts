import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import en from './en.json'

// Makes `t` reject keys that are not in the catalogue.
declare module 'i18next' {
  interface CustomTypeOptions {
    resources: { translation: typeof en }
  }
}

void i18n.use(initReactI18next).init({
  lng: 'en',
  fallbackLng: 'en',
  resources: { en: { translation: en } },
  // React already escapes text.
  interpolation: { escapeValue: false },
})

export default i18n
