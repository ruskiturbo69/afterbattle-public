import { describe, expect, it } from "vitest";

import packageJson from "../package.json";
import tauriConfig from "../src-tauri/tauri.conf.json";
import capability from "../src-tauri/capabilities/default.json";
import { APP_NAME, APP_VERSION, RELEASE_CHANNEL } from "./release";

describe("private alpha identity",()=>{
  it("keeps product, visible version, package and Tauri metadata aligned",()=>{
    expect(APP_NAME).toBe("Afterbattle");
    expect(RELEASE_CHANNEL).toBe("Private alpha");
    expect(APP_VERSION).toBe("0.1.0-alpha.1");
    expect(packageJson.version).toBe(APP_VERSION);
    expect(tauriConfig.version).toBe(APP_VERSION);
    expect(tauriConfig.productName).toBe(APP_NAME);
    expect(tauriConfig.identifier).toBe("app.afterbattle.desktop");
  });
  it("keeps the release frontend local with no broad capability grants",()=>{
    expect(tauriConfig.build.frontendDist).toBe("../dist");
    expect(tauriConfig.app.security.csp).toContain("default-src 'self'");
    expect(tauriConfig.app.security.csp).toContain("object-src 'none'");
    expect(capability.permissions).toEqual([]);
  });
});
