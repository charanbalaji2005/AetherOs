// stands in for the desktop: shows a picture at the preferred size, and follows a change (as GNOME should)
#include <stdio.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdint.h>
#include <errno.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
#define P(x) (uintptr_t)(x)
int main(void){ int fd=-1; while((fd=open("/dev/dri/card0",O_RDWR))<0) usleep(200000);
 uint32_t cr[16],co[16],en[16],fb0[16]; int lw=0,lh=0;
 for(;;){ struct drm_mode_card_res r={.crtc_id_ptr=P(cr),.connector_id_ptr=P(co),.encoder_id_ptr=P(en),.fb_id_ptr=P(fb0),.count_crtcs=16,.count_connectors=16,.count_encoders=16,.count_fbs=16};
  if(ioctl(fd,DRM_IOCTL_MODE_GETRESOURCES,&r)){perror("res");return 1;}
  static struct drm_mode_modeinfo m[128]; uint32_t e[8],p[64]; uint64_t v[64];
  struct drm_mode_get_connector c={.connector_id=co[0],.modes_ptr=P(m),.count_modes=128,.encoders_ptr=P(e),.count_encoders=8,.props_ptr=P(p),.prop_values_ptr=P(v),.count_props=64};
  struct drm_mode_get_connector c0={.connector_id=co[0]}; ioctl(fd,DRM_IOCTL_MODE_GETCONNECTOR,&c0); /* reads the sizes again */
  if(ioctl(fd,DRM_IOCTL_MODE_GETCONNECTOR,&c)){perror("con");return 1;}
  if(!c.count_modes||(m[0].hdisplay==lw&&m[0].vdisplay==lh)){usleep(300000);continue;}
  lw=m[0].hdisplay;lh=m[0].vdisplay; printf("KMS: state %u modes %u preferred %dx%d\n",c.connection,c.count_modes,lw,lh); fflush(stdout);
  for(unsigned i=0;i<c.count_modes;i++) if(m[i].hdisplay==1280&&m[i].vdisplay==800) printf("   1280x800 clock %u h %u v %u flags %x type %x\n",m[i].clock,m[i].htotal,m[i].vtotal,m[i].flags,m[i].type);
  struct drm_mode_create_dumb d={.width=lw,.height=lh,.bpp=32}; if(ioctl(fd,DRM_IOCTL_MODE_CREATE_DUMB,&d)){perror("dumb");continue;}
  struct drm_mode_map_dumb md={.handle=d.handle}; ioctl(fd,DRM_IOCTL_MODE_MAP_DUMB,&md); uint32_t*px=mmap(0,d.size,3,MAP_SHARED,fd,md.offset); for(int y=0;y<lh;y++)for(int x=0;x<lw;x++) px[y*d.pitch/4+x]=((x*255/lw)<<16)|((y*255/lh)<<8)|64;
  struct drm_mode_fb_cmd f={.width=lw,.height=lh,.pitch=d.pitch,.bpp=32,.depth=24,.handle=d.handle}; if(ioctl(fd,DRM_IOCTL_MODE_ADDFB,&f)){perror("addfb");continue;}
  struct drm_mode_crtc s={.set_connectors_ptr=P(co),.count_connectors=1,.crtc_id=cr[0],.fb_id=f.fb_id,.mode_valid=1,.mode=m[0]};
  int x=ioctl(fd,DRM_IOCTL_MODE_SETCRTC,&s); printf("KMS: set %dx%d: %s\n",lw,lh,x?strerror(errno):"ok"); fflush(stdout);
  struct drm_mode_fb_dirty_cmd dd={.fb_id=f.fb_id}; ioctl(fd,DRM_IOCTL_MODE_DIRTYFB,&dd);
 } }
