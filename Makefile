PLUGIN_NAME=		selfservicevpn
PLUGIN_VERSION=		1.0.1
PLUGIN_COMMENT=		Self-Service VPN (VLESS+Reality, Hysteria2, AmneziaWG, Residential Exit Nodes)
PLUGIN_DEPENDS=		xray-core
PLUGIN_MAINTAINER=	andy@starship.nexus
PLUGIN_TIER=		3
PLUGIN_WWW=		https://github.com/hongkongkiwi/opnsense-os-selfservice-vpn
PLUGIN_DEVEL=		yes

.include "../../Mk/plugins.mk"
