#include <dlfcn.h>
#include <stdio.h>
#include <stdint.h>
int main(int c,char**v,char**e){ void*rt=dlopen("/usr/lib/virtualbox/VBoxRT.so",RTLD_NOW|RTLD_GLOBAL); if(!rt){puts(dlerror());return 9;}
 int(*init)(uint32_t,uint32_t,int,char***,const char*)=dlsym(rt,"RTR3InitEx"); if(!init){puts("no RTR3InitEx");return 9;}
 uint32_t f=(1u<<17)|((4u|8u)<<18)|(1u<<16); int rc=init(2,f,c,&v,0); fprintf(stderr,"init rc=%d\n",rc); if(rc<0)return 8;
 void*m=dlopen("/usr/lib/virtualbox/VBoxHeadless.so",RTLD_NOW|RTLD_GLOBAL); if(!m){puts(dlerror());return 9;}
 int(*t)(int,char**,char**)=dlsym(m,"TrustedMain"); return t(c,v,e); }
