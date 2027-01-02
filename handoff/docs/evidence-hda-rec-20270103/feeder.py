import ctypes,time,struct,os
asound=ctypes.CDLL('libasound.so.2')
p=ctypes.c_void_p(); r=asound.snd_pcm_open(ctypes.byref(p),b'default',0,0)
print('open',r)
asound.snd_pcm_set_params(p,2,3,2,48000,1,50000)
asound.snd_pcm_prepare(p)
t0=time.time()
while time.time()-t0 < 8:
    vals=[]
    for i in range(4800):
        vals.append(int(15000*((i%32)/16.0-1)))
    b=struct.pack('<%dh'%len(vals),*vals)
    asound.snd_pcm_writei(p,b,4800)
asound.snd_pcm_close(p)
