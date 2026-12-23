// @ts-check
import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";
import starlightLlmsTxt from "starlight-llms-txt";

export default defineConfig({
  site: "https://rops.metablock.io",
  // the release notes page renders docs/release-notes.md, outside this folder
  vite: { server: { fs: { allow: [".."] } } },
  integrations: [
    starlight({
      title: "rOps",
      description:
        "Operations tool for Docker images, Helm charts and Metablock deployments",
      // llms.txt, llms-full.txt and llms-small.txt, with links to what is not
      // part of these pages
      plugins: [
        starlightLlmsTxt({
          optionalLinks: [
            {
              label: "Release notes",
              url: "https://raw.githubusercontent.com/quantmind/rops/main/docs/release-notes.md",
              description: "the changes of every version of rops",
            },
            {
              label: "Metablock documentation",
              url: "https://docs.metablock.io/llms.txt",
              description:
                "what spaces, blocks, servers and applications are",
            },
          ],
        }),
      ],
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
        {
          label: "Guides",
          items: [
            { label: "Helm charts", link: "/guides/helm-charts/" },
            { label: "GitHub Actions", link: "/github-actions/" },
          ],
        },
        { label: "Commands", items: [{ autogenerate: { directory: "commands" } }] },
        { label: "Release notes", link: "/release-notes/" },
      ],
    }),
  ],
});
