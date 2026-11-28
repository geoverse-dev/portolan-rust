# Scope

Mirror the shared SDK behavior, not another language's signatures. Native typed Catalog, Collection, Item, Link, and Asset models preserve raw JSON. Local and optional synchronous HTTP transports implement reading. Graph authoring supports copy-on-write editing, documentation, deterministic plans, and explicit managed deletion.

Metadata validation covers the shared Portolan 0.2.0 and 0.3.0 profile. It does not inspect asset bytes, CORS, range support, or live hosting. Rashid remains the complete validator. There is no geospatial processing, asset checksum calculation, storage publishing, registry client, or implicit filesystem I/O in authoring. Applications can provide a custom `Transport`.
