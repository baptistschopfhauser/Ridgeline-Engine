// One workgroup per 16x16 tile. Offsets and texture addresses are in words.
Buffer<uint> data : register(t0);
RWBuffer<uint> result : register(u0);

float f(uint addr) {return asfloat(data[addr]);}
uint3 unpack_rgb(uint x){return uint3(x >> 16,x >> 8,x)&255;}
float decodeSRGB(float v){return v<=0.04045?v/12.92:pow((v+0.055)/1.055,2.4);}
float encodeSRGB(float v){v=v/(1+v);return v<=0.0031308?v*12.92:1.055*pow(v,1.0/2.4)-0.055;}
[numthreads(16,16,1)]
void main(uint3 gid:SV_GroupID,uint3 tid:SV_DispatchThreadID) {
    uint w=data[0],h=data[1];
    if(tid.x>=w || tid.y>=h)return;
    uint tile=gid.y*((w+15)/16)+gid.x;
    uint base=4+h+tile;
    bool compact=data[3]!=0;
    float nearest=f(4+tid.y);
    uint color=0, id=0;
    float2 pos=float2(tid.xy)+0.5;
    [loop] for(uint j=data[base];j<data[base+1];++j){
        uint t=data[j];
        float2 delta=pos-float2(f(t),f(t+1));
        float l=dot(delta,float2(f(t+5),f(t+6)));
        float m=dot(delta,float2(f(t+10),f(t+11)));
        if(l< -0.00001 || m< -0.00001 || l+m>1.00001)continue;
        float z=f(t+2)+l*f(t+7)+m*f(t+12);
        if(z<=nearest)continue;
        uint rgb=data[t+15], tex=data[t+16],flags=data[t+23];
        if(tex!=0){
            float2 uv=float2(f(t+3),f(t+4))+l*float2(f(t+8),f(t+9))+m*float2(f(t+13),f(t+14));
            uint2 size=uint2(data[t+17],data[t+18]);
            uv/=max(1.0+f(2)*z,0.000001);
            uint2 xy=min((uint2)(((flags&2)!=0?saturate(uv):frac(uv))*size),size-1);
            rgb=data[tex+xy.x+(size.y-1-xy.y)*size.x];
            if((flags&4)==0 && (rgb>>24)<128)continue;
        }
        uint3 lit=(unpack_rgb(rgb)*unpack_rgb(data[t+19])/255*data[t+20])>>8;
        if(flags!=0){
            float3 baseRGB=(unpack_rgb(rgb)*unpack_rgb(data[t+19])/255)/255.0;
            float3 hdr=float3(decodeSRGB(baseRGB.x),decodeSRGB(baseRGB.y),decodeSRGB(baseRGB.z))*float3(f(t+24),f(t+25),f(t+26))+float3(f(t+27),f(t+28),f(t+29));
            lit=(uint3)round(255*float3(encodeSRGB(hdr.x),encodeSRGB(hdr.y),encodeSRGB(hdr.z)));
        }
        nearest=z;
        color=0xff000000|(lit.x<<16)|(lit.y<<8)|lit.z;
        id=data[t+(compact ? 22 : 21)];
    }
    uint at=tid.y*w+tid.x;
    if(compact){
        result[at]=(color&0xffffff)|(id<<24);
    }else{
        result[2*at]=color;
        result[2*at+1]=id;
    }
}
