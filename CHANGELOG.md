# Changelog

Every release of kubelint, newest first. The nightly release workflow writes this file.

Older releases are listed on the [releases page](https://github.com/YassWorks/kubelint/releases).

## [0.45.0] - 2026-12-30

### Features

- add KL3008 autoscaled-replicas (#289)
- add KL3007 unmatched-service-selector (#288)
- add KL3006 blocking-disruption-budget (#287)
- add KL1014 zero-surge-and-unavailable (#280)
- add KL1013 request-limit-mismatch (#279)
- report negative resource quantities in KL1007 (#278)

### Fixes

- type a scalar by its explicit tag, as kubectl does (#285)

### Performance

- stop quadratic slowdowns on duplicate objects and \' escapes (#286)

### Other changes

- ask for code actions again when VS Code cancels the request (#282)

## [0.44.1] - 2026-12-28

### Fixes

- publish every platform's extension file to the Marketplace (#277)

## [0.44.0] - 2026-12-28

### Features

- publish the extension to the VS Code Marketplace (#275)
- include kubelint in the extension (#272)
- release a native Windows ARM64 binary (#271)

## [0.43.0] - 2026-12-28

### Features

- add the kubelint brand (#270)
- add KL2022 writable-cgroup-mount (#265)
- add KL2021 user-namespace-proc-mount (#264)
- add KL2020 restricted-volume-type (#263)

## [0.42.0] - 2026-12-28

### Features

- add KL2019 unrestricted-capabilities (#260)
- add KL2018 missing-seccomp-profile (#259)

### Other changes

- define the example.com custom resource kinds before checking fixtures (#258)

## [0.41.0] - 2026-12-27

### Features

- report a container's hostCgroupNamespace in KL2004 (#256)
- check APIService and ClusterTrustBundle names against their spec in KL1008 (#255)
- check IPAddress, StorageVersion and LeaseCandidate names in KL1008 (#254)

## [0.40.0] - 2026-12-26

### Features

- check the label keys of affinity terms and spread constraints in KL1010 (#252)
- support Kubernetes 1.38 and drop 1.34 (#250)

## [0.39.0] - 2026-12-25

### Features

- check the label selectors of affinity terms in KL1010 (#247)
- check the names of the built-in kinds outside BuiltinKind in KL1008 (#245)
- know the scope of every built-in cluster-scoped kind in KL1004 and KL1008 (#244)

## [0.38.0] - 2026-12-22

### Features

- check the keys and values of matchExpressions in KL1010 (#241)
- add KL1107 invalid-base64 (#239)
- check nodeSelector and more label selectors in KL1010 (#240)
- report integers outside a 32-bit field's range in KL1102 (#238)

## [0.37.0] - 2026-12-21

### Features

- check more fields with a fixed set of values in KL1106 (#237)
- check a container's restartPolicy from 1.35 in KL1106 (#235)
- accept only Never with a podFailurePolicy in KL1106 (#234)
- report a Job pod template without restartPolicy in KL1103 (#233)

## [0.36.0] - 2026-12-20

### Features

- check a pod template's restartPolicy by kind in KL1106 (#230)
- report empty required values in KL1103 (#229)
- report the nested fields KL1103 misses beyond the schema (#228)

### Other changes

- give each test client its own folder (#226)

## [0.35.0] - 2026-12-19

### Features

- report a missing or null spec in KL1103 (#225)
- add a source.fixAll.kubelint code action (#223)

## [0.34.0] - 2026-12-18

### Features

- reload kubelint.toml when it changes on disk (#220)
- add KL0004 invalid-encoding (#219)
- add KL1012 empty-selector (#218)

## [0.33.0] - 2026-12-17

### Features

- add KL2017 unmasked-proc-mount (#216)
- add KL2016 probe-or-lifecycle-host (#215)
- add KL2015 windows-host-process (#214)
- add KL2014 custom-selinux-options (#213)
- add KL2013 unsafe-sysctl (#212)

## [0.32.0] - 2026-12-15

### Features

- add KL2012 unconfined-apparmor-profile (#211)
- add KL2011 unconfined-seccomp-profile (#210)
- add KL2010 host-port (#208)

## [0.31.0] - 2026-12-14

### Features

- add a VS Code extension that starts kubelint server (#202)
- set KL2009 readOnlyRootFilesystem to true as an unsafe fix (#200)
- offer each fix and a suppression comment as quick fixes (#199)

### Other changes

- set up VS Code, Neovim and other LSP clients (#204)
- attach the VS Code extension to each GitHub Release (#203)

## [0.30.0] - 2026-12-13

### Features

- add kubelint server, publishing diagnostics on open, change and save (#198)

## [0.29.0] - 2026-12-12

### Features

- set KL2002 allowPrivilegeEscalation to false as an unsafe fix (#194)

### Other changes

- move settings resolution into the kubelint_settings crate (#196)

## [0.28.0] - 2026-12-11

### Features

- rename a KL1101 key to its suggestion as an unsafe fix (#192)
- mark findings that --fix can fix in human output (#191)
- add check --diff (#190)
- add check --fix and --unsafe-fixes (#189)

## [0.27.0] - 2026-12-10

### Features

- quote a KL1102 scalar where a string belongs as a safe fix (#186)
- keep the byte and date-time formats of string fields (#185)
- quote a KL1009 env value as a safe fix (#183)
- drop fixes that edit an aliased anchor (#180)
- apply the fixes of a file's findings in passes (#179)

### Other changes

- check each fixed case against the API server (#181)

## [0.26.0] - 2026-12-09

### Features

- report alpha and beta versions deprecated inside the window in KL1105 (#176)
- report alpha and beta versions removed inside the window in KL1104 (#174)

### Other changes

- serve every API version on the end to end server (#175)

## [0.25.0] - 2026-12-08

### Features

- add KL1105 deprecated-api-version (#170)
- add KL1104 removed-api-version (#169)

### Performance

- validate each object once for all schema rules (#171)

## [0.24.0] - 2026-12-07

### Features

- add KL1106 invalid-enum-value (#165)
- extend KL1103 to Services, Jobs, CronJobs, autoscalers and pod containers (#163)
- add KL1103 missing-required-field (#162)

## [0.23.0] - 2026-12-06

### Features

- add KL1102 invalid-field-type (#159)
- add KL1101 unknown-field (#158)
- add the span-aware schema validator (#157)

### Other changes

- check the syntax rules against how kubectl reads the YAML (#155)
- check that the server accepts every KL2008, KL2009 and reliability case (#154)
- check KL1004 against the API server with real requests (#153)

## [0.22.2] - 2026-11-22

### Fixes

- check KL1008 Service and ReplicationController names for the selected Kubernetes version (#150)

### Other changes

- check KL1001 and KL1002 against kubectl and the API server (#149)
- check KL1003, KL1008 and KL1010 against the API server (#148)

## [0.22.1] - 2026-11-20

### Other changes

- check KL1005, KL1006, KL1007, KL1009 and KL1011 against the API server (#146)
- check the Pod Security rule fixtures against a real API server (#144)

## [0.22.0] - 2026-11-19

### Features

- add --kubernetes-version and the kubernetes-version key (#142)
- embed the schemas of Kubernetes 1.34 to 1.37 (#141)
- import a Kubernetes version's OpenAPI schemas (#140)

## [0.21.1] - 2026-11-18

### Other changes

- publish a container image to ghcr.io (#138)

## [0.21.0] - 2026-11-18

### Features

- add kubelint self update (#135)

### Other changes

- publish a Homebrew formula (#137)

## [0.20.3] - 2026-11-17

### Other changes

- build and publish releases with dist (#133)
