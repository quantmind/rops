// @ts-check
import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://rops.metablock.io",
  // the release notes page renders docs/release-notes.md, outside this folder
  vite: { server: { fs: { allow: [".."] } } },
  integrations: [
    starlight({
      title: "rOps",
      description:
        "Operations tool for Docker images, Helm charts and Metablock deployments",
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: "https://github.com/quantmind/rops",
        },
      ],
      sidebar: [
        { label: "What is rOps", link: "/" },
        { label: "Getting started", link: "/getting-started/" },
        { label: "Configuration", link: "/configuration/" },
        { label: "GitHub Actions", link: "/github-actions/" },
        { label: "Commands", items: [{ autogenerate: { directory: "commands" } }] },
        { label: "Release notes", link: "/release-notes/" },
      ],
    }),
  ],
});
