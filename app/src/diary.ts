export { diaryToday, type Today } from "./api/documents";

declare module "./core" {
  interface Filed {
    diary?: boolean;
  }
}
