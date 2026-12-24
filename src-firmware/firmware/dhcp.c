// TinyUSB's small DHCP server. The one in the WiFi library always announces a default gateway,
// which could take the PC's internet traffic to the Pico.
#include "dhcp.h"
#include <../lib/networking/dhserver.c>

static dhcp_entry_t leases[] = {
    {{0}, IPADDR4_INIT_BYTES(192, 168, 7, 2), 24 * 60 * 60},
    {{0}, IPADDR4_INIT_BYTES(192, 168, 7, 3), 24 * 60 * 60},
};

static const dhcp_config_t settings = {
    .router = {0},
    .port = 67,
    .dns = {0},
    .domain = NULL,
    .num_entry = 2,
    .entries = leases,
};

bool dhcpBeginUsb(struct netif* usb) {
  if (dhserv_init(&settings) != ERR_OK) return false;
  udp_bind_netif(pcb, usb);  // never answer on the home network
  return true;
}

void dhcpUsbYield(bool yield) {
  if (pcb) pcb->local_port = yield ? 0 : settings.port;
}
