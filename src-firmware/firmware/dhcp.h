#pragma once
#include <lwip/netif.h>

#ifdef __cplusplus
extern "C"
#endif
/// Give the PC on the other end of the USB cable an address. Call with the lwIP lock held.
bool dhcpBeginUsb(struct netif* usb);

#ifdef __cplusplus
extern "C"
#endif
/// Leave port 67 for a moment, so that the Wi-Fi library can open its own server on it. lwIP refuses a
/// second one even though each only answers on its own interface. Call with the lwIP lock held.
void dhcpUsbYield(bool yield);
