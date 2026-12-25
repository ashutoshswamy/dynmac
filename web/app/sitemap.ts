import type { MetadataRoute } from "next";
import { SITE } from "@/lib/links";

export default function sitemap(): MetadataRoute.Sitemap {
  return [{ url: SITE }];
}
